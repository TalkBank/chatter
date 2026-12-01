//! Reference-derived spelling and source-coordinate boundaries. Display text
//! derives from structure; source slices remain separately owned evidence.
use super::*;
use talkbank_model::alignment::helpers::{WordItem, walk_words};
use talkbank_model::model::SemanticEq;

/// Category, content order, form and alignment remain independent contracts.
/// Guards: phonological fragments preserve ordered features, source extent and tier-domain policy.
/// Kind: wire
/// Not a type: Fragment types retain categories, while the external spellings must still produce the exact ordered feature nodes, source extents and domain-specific counting behavior.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn phonological_fragments_preserve_typed_features_source_and_tier_policy() {
    use talkbank_model::alignment::helpers::{TierDomain, TierWord};
    use talkbank_model::model::{
        CADelimiterType, FormType, TranscriptName, WordCategory, WordContent,
    };
    use talkbank_model::{ChatParser, ErrorCollector, ParseOutcome};

    #[derive(Debug, PartialEq, Eq)]
    enum Element {
        Text,
        Lengthening,
        Repetition,
        Phonetic,
    }
    use Element::{Lengthening as L, Phonetic as P, Repetition as R, Text as T};
    let expected = [
        ("&+gr", vec![T], None),
        ("&+br:", vec![T, L], None),
        ("&+k:ra", vec![T, L, T], None),
        ("&+↫b-b↫ba", vec![R, T, R, T], None),
        ("&+tʃ@u", vec![P], Some(FormType::U)),
    ];
    let source = std::fs::read_to_string(
        workspace_root().join("corpus/reference/word-features/phonological-fragments.cha"),
    )
    .expect("authored fragment reference");
    let parser = TreeSitterParser::new().expect("parser");
    let file = strict_parse(parser.parse_chat_file(&source)).expect("clean fragment reference");
    let file = file.align().observe_validation(
        talkbank_model::RuleSelection::new(),
        &talkbank_model::NullErrorSink,
        TranscriptName::Anonymous,
    );
    let validation = file.validation_diagnostics();
    assert!(validation.is_empty(), "{:?}", validation);
    let mut words = Vec::new();
    for utterance in file.utterances() {
        walk_words(
            &utterance.main.content.content,
            None,
            &mut |item| match item {
                WordItem::Word(word) => words.push(word),
                WordItem::ReplacedWord(_) | WordItem::Separator(_) => {
                    panic!("unreplaced fragments")
                }
            },
        );
    }
    assert_eq!(words.len(), expected.len());
    for (word, (spelling, sequence, form)) in words.into_iter().zip(expected) {
        let actual: Vec<_> = word
            .content()
            .iter()
            .map(|item| match item {
                WordContent::Text(_) => T,
                WordContent::Lengthening(value) => {
                    assert_eq!(value.count.get(), 1);
                    L
                }
                WordContent::CADelimiter(value) => {
                    assert_eq!(value.delimiter_type, CADelimiterType::SegmentRepetition);
                    R
                }
                WordContent::Phonetic(value) => {
                    assert_eq!(value.as_ref(), "tʃ");
                    P
                }
                WordContent::Shortening(_)
                | WordContent::OverlapPoint(_)
                | WordContent::CAElement(_)
                | WordContent::StressMarker(_)
                | WordContent::SyllablePause(_)
                | WordContent::UnderlineBegin(_)
                | WordContent::UnderlineEnd(_)
                | WordContent::CompoundMarker(_)
                | WordContent::CliticBoundary(_)
                | WordContent::LinkageMarker(_) => panic!("unexpected fragment content: {item:?}"),
            })
            .collect();
        assert_eq!(actual, sequence, "{spelling}");
        assert_eq!(word.category(), Some(&WordCategory::PhonologicalFragment));
        assert_eq!(word.form_type().cloned(), form);
        assert_eq!(word.language_marker().cloned(), None);
        assert_eq!(word.part_of_speech, None);
        assert_eq!(
            source.get(
                word.location.span().expect("located").start()
                    ..word.location.span().expect("located").end()
            ),
            Some(spelling)
        );
        for (domain, counts) in [
            (TierDomain::Mor, false),
            (TierDomain::Wor, false),
            (TierDomain::Pho, true),
            (TierDomain::Sin, true),
        ] {
            assert_eq!(
                TierWord::admit(word, domain).is_some(),
                counts,
                "{spelling}: {domain:?}"
            );
        }
        let errors = ErrorCollector::new();
        let fragment = ChatParser::parse_word(
            &parser,
            spelling,
            word.location.span().expect("located").start(),
            &errors,
        );
        assert!(errors.is_empty(), "{:?}", errors.to_vec());
        let ParseOutcome::Parsed(fragment) = fragment else {
            panic!("fragment refused")
        };
        assert_eq!(fragment.location, word.location);
        assert_eq!(fragment.to_chat(), spelling);
        assert!(fragment.semantic_eq(word));
    }
    assert_eq!(file.unvalidated_text().into_unvalidated_string(), source);
}

/// The invalid controls add exactly one annotation at a parsed word boundary.
/// Guards: adding a replacement to a fragment produces only its specified new diagnostic.
/// Kind: wire
/// Not a type: Adding replacement bytes can change the parsed host category or diagnostics, so the mutated source must retain the original fragment and produce only the specified new finding.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn fragment_feature_specs_reject_only_the_added_replacement() {
    use talkbank_model::ErrorCode;
    use talkbank_model::model::{TranscriptName, WordCategory};
    let parser = TreeSitterParser::new().expect("parser");
    let source_for =
        |name: &str| talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E387/{name}"));
    for (control, mutation, annotation) in [
        (
            "lengthened-fragment-without-replacement.cha",
            "replacement-on-a-lengthened-fragment.cha",
            " [: branch]",
        ),
        (
            "fragment-with-interior-lengthening-without-replacement.cha",
            "replacement-on-a-fragment-with-interior-lengthening.cha",
            " [: craft]",
        ),
        (
            "fragment-with-segment-repetition-without-replacement.cha",
            "replacement-on-a-fragment-with-segment-repetition.cha",
            " [: bay]",
        ),
        (
            "phonetic-fragment-without-replacement.cha",
            "replacement-on-a-fragment-with-phonetic-form.cha",
            " [: cheer]",
        ),
    ] {
        let source = source_for(control);
        let file = strict_parse(parser.parse_chat_file(&source)).expect("clean control");
        let mut words = Vec::new();
        for utterance in file.utterances() {
            walk_words(
                &utterance.main.content.content,
                None,
                &mut |item| match item {
                    WordItem::Word(word) => words.push(word.clone()),
                    WordItem::ReplacedWord(_) | WordItem::Separator(_) => {
                        panic!("unreplaced control")
                    }
                },
            );
        }
        assert_eq!(words.len(), 1);
        let word = &words[0];
        assert_eq!(word.category(), Some(&WordCategory::PhonologicalFragment));
        let boundary = word.location.span().expect("located").end();
        let before = source.get(..boundary).expect("UTF-8 prefix");
        let after = source.get(boundary..).expect("UTF-8 suffix");
        let file = file.align().observe_validation(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            TranscriptName::Anonymous,
        );
        let validation = file.validation_diagnostics();
        assert!(validation.is_empty(), "{:?}", validation);
        assert_eq!(file.unvalidated_text().into_unvalidated_string(), source);
        let mutation_source = source_for(mutation);
        assert_eq!(
            format!("{before}{annotation}{after}"),
            mutation_source,
            "only the annotation is inserted: {mutation}"
        );
        let mutated =
            strict_parse(parser.parse_chat_file(&mutation_source)).expect("clean mutation parse");
        let mut produced = Vec::new();
        for utterance in mutated.utterances() {
            walk_words(
                &utterance.main.content.content,
                None,
                &mut |item| match item {
                    WordItem::ReplacedWord(replaced) => produced.push(replaced.word.clone()),
                    WordItem::Word(_) | WordItem::Separator(_) => panic!("one replaced fragment"),
                },
            );
        }
        assert_eq!(produced.len(), 1);
        assert!(produced[0].semantic_eq(word));
        assert_eq!(produced[0].location, word.location);
        let mutated = mutated.align().observe_validation(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            TranscriptName::Anonymous,
        );
        let errors = mutated.validation_diagnostics();
        let diagnostics = errors;
        assert_eq!(diagnostics.len(), 1, "{mutation}: {diagnostics:?}");
        assert_eq!(diagnostics[0].code, ErrorCode::ReplacementOnFragment);
        assert_eq!(
            mutated.unvalidated_text().into_unvalidated_string(),
            mutation_source
        );
    }
}

// Test concurrency talkbank-parser-tests-word-spelling-corpus-isolation: each test owns its
// parser, schema and findings; immutable fixture reads share no mutable state.

// Test state talkbank-parser-tests-word-spelling-corpus-state: read-only checked-in reference and
// validation-error fixtures; native parsers and schema compiler run in process.

/// Opaque suffix decoding must retain authored candidates, even the unknown
/// codes whose invalidity belongs to later registry validation. Marker JSON
/// and the public word-fragment boundary preserve that same spelling/order.
/// Guards: Authored candidate suffixes preserve codes and source spelling
/// Kind: wire
/// Not a type: Suffix variants carry their own scalar or candidate-list payload. Source slices come
///   from the producing fixture and word span; imported words lose source coordinates and retain
///   structured spelling. Eleven spec files pin the actual suffix wire tags, code order and
///   offset-preserving fragment lowering.
/// State: [talkbank-parser-tests-word-spelling-corpus-state]
/// Concurrency: [talkbank-parser-tests-word-spelling-corpus-isolation]
#[test]
fn language_candidate_suffix_specs_preserve_every_code_and_source_spelling() {
    use talkbank_model::model::WordLanguageMarker;
    use talkbank_model::{ChatParser, ErrorCollector, ParseOutcome};

    let parser = TreeSitterParser::new().expect("parser");
    enum Suffix {
        Explicit(&'static str),
        Multiple(&'static [&'static str]),
        Ambiguous(&'static [&'static str]),
    }
    impl Suffix {
        fn wire(self) -> serde_json::Value {
            match self {
                Self::Explicit(code) => serde_json::json!({"type": "explicit", "code": code}),
                Self::Multiple(codes) => serde_json::json!({"type": "multiple", "code": codes}),
                Self::Ambiguous(codes) => serde_json::json!({"type": "ambiguous", "code": codes}),
            }
        }
    }
    use talkbank_parser_tests::repo_paths::spec_example;
    for (spec, source, suffix) in [
        (
            "rules/E519/word-switch-unknown-code",
            spec_example("rules/E519/word-switch-unknown-code.cha"),
            Suffix::Explicit("qzz"),
        ),
        (
            "rules/E519/word-switch-real-code",
            spec_example("rules/E519/word-switch-real-code.cha"),
            Suffix::Explicit("spa"),
        ),
        (
            "rules/E519/ambiguous-word-real-codes",
            spec_example("rules/E519/ambiguous-word-real-codes.cha"),
            Suffix::Ambiguous(&["spa", "fra"]),
        ),
        (
            "rules/E519/ambiguous-word-second-unknown",
            spec_example("rules/E519/ambiguous-word-second-unknown.cha"),
            Suffix::Ambiguous(&["spa", "qzz"]),
        ),
        (
            "rules/E519/ambiguous-word-first-unknown",
            spec_example("rules/E519/ambiguous-word-first-unknown.cha"),
            Suffix::Ambiguous(&["qzz", "fra"]),
        ),
        (
            "rules/E519/mixed-word-real-codes",
            spec_example("rules/E519/mixed-word-real-codes.cha"),
            Suffix::Multiple(&["spa", "fra"]),
        ),
        (
            "rules/E519/mixed-word-unknown-code",
            spec_example("rules/E519/mixed-word-unknown-code.cha"),
            Suffix::Multiple(&["spa", "qzz"]),
        ),
        (
            "rules/E220/mixed-language-candidate-permits-tone-digits.cha",
            spec_example("rules/E220/mixed-language-candidate-permits-tone-digits.cha"),
            Suffix::Multiple(&["eng", "zho"]),
        ),
        (
            "rules/E220/replace-the-digit-permitting-mixed-candidate-with-french.cha",
            spec_example("rules/E220/replace-the-digit-permitting-mixed-candidate-with-french.cha"),
            Suffix::Multiple(&["eng", "fra"]),
        ),
        (
            "rules/E220/ambiguous-language-candidate-permits-tone-digits.cha",
            spec_example("rules/E220/ambiguous-language-candidate-permits-tone-digits.cha"),
            Suffix::Ambiguous(&["eng", "zho"]),
        ),
        (
            "rules/E220/replace-the-digit-permitting-ambiguous-candidate-with-french.cha",
            spec_example(
                "rules/E220/replace-the-digit-permitting-ambiguous-candidate-with-french.cha",
            ),
            Suffix::Ambiguous(&["eng", "fra"]),
        ),
    ] {
        let file = strict_parse(parser.parse_chat_file(&source)).expect("spec syntax parses");
        let mut marked = Vec::new();
        for utterance in file.utterances() {
            walk_words(&utterance.main.content.content, None, &mut |item| {
                let word = match item {
                    WordItem::Word(word) => word,
                    WordItem::ReplacedWord(replaced) => &replaced.word,
                    WordItem::Separator(_) => return,
                };
                if word.language_marker().is_some() {
                    marked.push(word);
                }
            });
        }
        assert_eq!(marked.len(), 1, "spec has exactly one suffix: {spec}");
        let word = marked[0];
        let marker = word.language_marker().expect("authored suffix retained");
        let wire = suffix.wire();
        assert_eq!(
            serde_json::to_value(marker).expect("marker JSON"),
            wire,
            "{spec}"
        );
        let restored: WordLanguageMarker =
            serde_json::from_value(wire).expect("marker wire restores");
        assert_eq!(&restored, marker, "{spec}");
        let spelling = source
            .get(
                word.location.span().expect("located").start()
                    ..word.location.span().expect("located").end(),
            )
            .expect("producing source range");
        assert_eq!(word.to_chat(), spelling, "{spec}");
        let errors = ErrorCollector::new();
        let fragment = ChatParser::parse_word(
            &parser,
            spelling,
            word.location.span().expect("located").start(),
            &errors,
        );
        let completed = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
            .expect("suffix producer completed");
        assert!(completed.diagnostics().is_empty(), "{spec}: {completed:?}");
        let ParseOutcome::Parsed(fragment) = fragment else {
            panic!("authored suffix refused: {spec}");
        };
        assert_eq!(fragment.language_marker(), Some(marker), "{spec}");
        assert_eq!(fragment.location, word.location, "{spec}");
        assert_eq!(fragment.to_chat(), spelling, "{spec}");
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "{spec}"
        );
    }
}

/// Ordered combinations need stronger witnesses than a set of content kinds.
/// This fixture is independently authored; existing full-reference controls
/// also exercise its source, wire and builder boundaries.
/// Guards: shortening combinations preserve feature order, suffixes and replacement scope.
/// Kind: wire
/// Not a type: Independent feature wrappers cannot prove that the supplied compound spelling lowers into the correct ordered shortening, suffix and replacement associations.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn shortening_combinations_preserve_typed_order_suffixes_and_replacement_scope() {
    use talkbank_model::model::{FormType, TranscriptName, WordContent, WordLanguageMarker};

    #[derive(Debug, PartialEq, Eq)]
    enum Element {
        Text,
        Shortening,
        Lengthening,
    }
    use Element::{Lengthening as L, Shortening as S, Text as T};
    let expected = [
        ("ca(f)é(s)", vec![T, S, T, S], None, false, false),
        ("(a)mi(go)", vec![S, T, S], None, false, false),
        ("(a)mi(g)o", vec![S, T, S, T], None, false, false),
        ("ca(f)é(s)ito", vec![T, S, T, S, T], None, false, false),
        ("chir(p)@o", vec![T, S], Some(FormType::O), false, false),
        ("(bu)ba@b", vec![S, T], Some(FormType::B), false, false),
        ("ca(f)é@c", vec![T, S, T], Some(FormType::C), false, false),
        ("pla(n)@s", vec![T, S], None, true, false),
        ("(a)migo@s", vec![S, T], None, true, false),
        ("ami(g)o@s", vec![T, S, T], None, true, false),
        ("chir(p)@o", vec![T, S], Some(FormType::O), false, true),
        ("ca(f)é", vec![T, S, T], None, false, true),
        ("(a)migo", vec![S, T], None, false, true),
        ("ca:(fé)", vec![T, L, S], None, false, false),
        ("(a)ga:in", vec![S, T, L, T], None, false, false),
        ("ca(f)é:", vec![T, S, T, L], None, false, false),
    ];
    let source = std::fs::read_to_string(
        workspace_root().join("corpus/reference/word-features/shortening-combinations.cha"),
    )
    .expect("canonical shortening reference");
    let parser = TreeSitterParser::new().expect("parser");
    let file = strict_parse(parser.parse_chat_file(&source)).expect("clean strict parse");
    let file = file.align().observe_validation(
        talkbank_model::RuleSelection::new(),
        &talkbank_model::NullErrorSink,
        TranscriptName::Anonymous,
    );
    let validation = file.validation_diagnostics();
    assert!(
        validation.iter().all(|d| !d.is_error()),
        "valid reference: {:?}",
        validation
    );
    let mut observed = Vec::new();
    for utterance in file.utterances() {
        walk_words(
            &utterance.main.content.content,
            None,
            &mut |item| match item {
                WordItem::Word(word) => observed.push((word, false)),
                WordItem::ReplacedWord(replaced) => observed.push((&replaced.word, true)),
                WordItem::Separator(_) => panic!("authored reference has no separators"),
            },
        );
    }
    assert_eq!(observed.len(), expected.len());
    for ((word, replaced), (spelling, sequence, form, language, replacement)) in
        observed.into_iter().zip(expected)
    {
        // A shortening is one element; its body adds none.
        let actual: Vec<Element> = word
            .content()
            .iter()
            .map(|item| match item {
                WordContent::Shortening(_) => S,
                WordContent::Text(_) => T,
                WordContent::Lengthening(v) => {
                    assert_eq!(v.count.get(), 1);
                    L
                }
                item @ (WordContent::Phonetic(_)
                | WordContent::OverlapPoint(_)
                | WordContent::CAElement(_)
                | WordContent::CADelimiter(_)
                | WordContent::StressMarker(_)
                | WordContent::SyllablePause(_)
                | WordContent::UnderlineBegin(_)
                | WordContent::UnderlineEnd(_)
                | WordContent::CompoundMarker(_)
                | WordContent::CliticBoundary(_)
                | WordContent::LinkageMarker(_)) => {
                    panic!("unexpected content in authored shortening control: {item:?}")
                }
            })
            .collect();
        assert_eq!(actual, sequence, "{spelling}");
        assert_eq!(word.form_type().cloned(), form, "{spelling}");
        assert_eq!(
            word.language_marker(),
            language.then_some(&WordLanguageMarker::Shortcut),
            "{spelling}"
        );
        assert_eq!(replaced, replacement, "{spelling}");
        assert_eq!(word.category(), None);
        assert_eq!(word.part_of_speech, None);
        assert_eq!(
            source.get(
                word.location.span().expect("located").start()
                    ..word.location.span().expect("located").end()
            ),
            Some(spelling)
        );
    }
    assert_eq!(
        file.unvalidated_text().into_unvalidated_string(),
        source,
        "source spelling and annotations survive together"
    );
}

/// Suffix decoding is separate from spoken-content validity: the legal
/// controls above and these mutations retain the same suffix types.
/// Guards: shortening suffixes cannot supply missing spoken material.
/// Kind: wire
/// Not a type: A suffix value is valid in its own domain, while the concrete shortening source can still lack spoken material required by the word rule.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn shortening_suffix_specs_do_not_supply_missing_spoken_material() {
    use talkbank_model::ErrorCode;
    use talkbank_model::model::{FormType, TranscriptName, WordContent, WordLanguageMarker};
    let parser = TreeSitterParser::new().expect("parser");
    for (example, spelling, form, language) in [
        (
            "rules/E209/a-form-suffix-does-not-supply-spoken-material.cha",
            "(chirp)@o",
            Some(FormType::O),
            false,
        ),
        (
            "rules/E209/a-language-suffix-does-not-supply-spoken-material.cha",
            "(amigo)@s",
            None,
            true,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let file =
            strict_parse(parser.parse_chat_file(&source)).expect("suffix mutation parses cleanly");
        let utterance = file.utterances().next().expect("one authored utterance");
        let mut words = Vec::new();
        walk_words(
            &utterance.main.content.content,
            None,
            &mut |item| match item {
                WordItem::Word(word) => {
                    if word
                        .content()
                        .iter()
                        .any(|item| matches!(item, WordContent::Shortening(_)))
                    {
                        words.push(word);
                    }
                }
                WordItem::ReplacedWord(_) | WordItem::Separator(_) => {
                    panic!("one ordinary shortened word")
                }
            },
        );
        assert_eq!(words.len(), 1);
        let word = words[0];
        assert!(matches!(word.content(), [WordContent::Shortening(_)]));
        assert_eq!(word.form_type().cloned(), form);
        assert_eq!(
            word.language_marker(),
            language.then_some(&WordLanguageMarker::Shortcut)
        );
        assert_eq!(
            source.get(
                word.location.span().expect("located").start()
                    ..word.location.span().expect("located").end()
            ),
            Some(spelling)
        );
        let file = file.align().observe_validation(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            TranscriptName::Anonymous,
        );
        let diagnostics = file.validation_diagnostics();
        assert_eq!(
            diagnostics.len(),
            1,
            "no suffix recovery or unrelated finding: {diagnostics:?}"
        );
        assert_eq!(diagnostics[0].code, ErrorCode::EmptySpokenContent);
    }
}

/// Attachment, order and byte coordinates are parser/source boundary contracts,
/// not inferred from a set of marker kinds. Whole-reference wire and builder
/// controls consume this independently authored fixture as well.
/// Guards: CA boundary combinations retain ordered element kinds and exact spelling.
/// Kind: wire
/// Not a type: Typed CA elements do not determine how the external combined delimiters are ordered or which exact source bytes the word retains.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn ca_boundary_combinations_preserve_typed_order_and_source_spelling() {
    use talkbank_model::model::{CADelimiterType, CAElementType, TranscriptName, WordContent};
    use talkbank_model::{ChatParser, ErrorCollector, ParseOutcome};

    #[derive(Debug, PartialEq, Eq)]
    enum Element {
        Text,
        CA(CAElementType),
        Delimiter(CADelimiterType),
        Overlap,
        UnderlineBegin,
        UnderlineEnd,
        Lengthening,
    }
    use CADelimiterType::{Creaky, Faster, HighPitch, Slower, SmileVoice, Softer, Unsure};
    use CAElementType::{Inhalation, PitchDown, PitchUp};
    use Element::Delimiter as D;
    use Element::{CA, Lengthening as L, Overlap as O, Text as T};
    use Element::{UnderlineBegin as B, UnderlineEnd as E};
    let expected = [
        ("⌈garden", "garden", vec![O, T]),
        ("∙café", "café", vec![CA(Inhalation), T]),
        ("\u{2}\u{1}sun\u{2}\u{2}rise", "sunrise", vec![B, T, E, T]),
        (
            "moon\u{2}\u{1}light\u{2}\u{2}",
            "moonlight",
            vec![T, B, T, E],
        ),
        ("↑harbor", "harbor", vec![CA(PitchUp), T]),
        ("lantern↓", "lantern", vec![T, CA(PitchDown)]),
        ("↓meadow", "meadow", vec![CA(PitchDown), T]),
        ("⌈∙willow", "willow", vec![O, CA(Inhalation), T]),
        (
            "wa\u{2}\u{1}ve\u{2}\u{2}:let",
            "wavelet",
            vec![T, B, T, E, L, T],
        ),
        ("ri\u{2}\u{1}:\u{2}\u{2}ver", "river", vec![T, B, L, E, T]),
        (
            "\u{2}\u{1}sea\u{2}\u{2}:side",
            "seaside",
            vec![B, T, E, L, T],
        ),
        (
            "↑ra\u{2}\u{1}in\u{2}\u{2}bow",
            "rainbow",
            vec![CA(PitchUp), T, B, T, E, T],
        ),
    ];
    let delimiter_expected = [
        ("°silver", "silver", vec![D(Softer), T]),
        ("lining°", "lining", vec![T, D(Softer)]),
        ("∆rolling", "rolling", vec![D(Faster), T]),
        ("stone∆", "stone", vec![T, D(Faster)]),
        ("⁇hidden", "hidden", vec![D(Unsure), T]),
        ("trail⁇", "trail", vec![T, D(Unsure)]),
        ("⁎velvet", "velvet", vec![D(Creaky), T]),
        ("moss⁎", "moss", vec![T, D(Creaky)]),
        ("∇gentle", "gentle", vec![D(Slower), T]),
        ("current∇", "current", vec![T, D(Slower)]),
        ("☺sunlit", "sunlit", vec![D(SmileVoice), T]),
        ("garden☺", "garden", vec![T, D(SmileVoice)]),
        ("▔higher", "higher", vec![D(HighPitch), T]),
        ("ridge▔", "ridge", vec![T, D(HighPitch)]),
        ("⌈°pearl", "pearl", vec![O, D(Softer), T]),
        ("mist°⌉", "mist", vec![T, D(Softer), O]),
        ("°ca:fé°", "café", vec![D(Softer), T, L, T, D(Softer)]),
        ("°tea:°", "tea", vec![D(Softer), T, L, D(Softer)]),
    ];
    let parser = TreeSitterParser::new().expect("parser");
    for (fixture, expected) in [
        ("word-boundary-combinations.cha", expected.as_slice()),
        ("delimiter-stretches.cha", delimiter_expected.as_slice()),
    ] {
        let source =
            std::fs::read_to_string(workspace_root().join("corpus/reference/ca").join(fixture))
                .expect("canonical CA boundary reference");
        let file = strict_parse(parser.parse_chat_file(&source)).expect("clean strict parse");
        let file = file.align().observe_validation(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            TranscriptName::Anonymous,
        );
        let validation = file.validation_diagnostics();
        assert!(
            talkbank_parser_tests::from_source::beyond_overlap_pairing_warnings(validation)
                .is_empty(),
            "valid reference: {:?}",
            validation
        );
        let mut observed = Vec::new();
        for utterance in file.utterances() {
            walk_words(
                &utterance.main.content.content,
                None,
                &mut |item| match item {
                    WordItem::Word(word) => observed.push(word),
                    WordItem::ReplacedWord(_) | WordItem::Separator(_) => {
                        panic!("authored reference contains only ordinary words")
                    }
                },
            );
        }
        assert_eq!(observed.len(), expected.len());
        for (word, (spelling, cleaned, sequence)) in observed.into_iter().zip(expected) {
            let actual: Vec<_> = word
                .content()
                .iter()
                .map(|item| match item {
                    WordContent::Text(_) => T,
                    WordContent::CAElement(value) => CA(value.element_type),
                    WordContent::CADelimiter(value) => D(value.delimiter_type),
                    WordContent::OverlapPoint(_) => O,
                    WordContent::UnderlineBegin(_) => B,
                    WordContent::UnderlineEnd(_) => E,
                    WordContent::Lengthening(value) => {
                        assert_eq!(value.count.get(), 1);
                        L
                    }
                    WordContent::Phonetic(_)
                    | WordContent::Shortening(_)
                    | WordContent::StressMarker(_)
                    | WordContent::SyllablePause(_)
                    | WordContent::CompoundMarker(_)
                    | WordContent::CliticBoundary(_)
                    | WordContent::LinkageMarker(_) => {
                        panic!("unexpected content in authored CA control: {item:?}")
                    }
                })
                .collect();
            assert_eq!(&actual, sequence, "{spelling:?}");
            assert_eq!(word.cleaned_text(), *cleaned, "{spelling:?}");
            assert_eq!(word.category(), None);
            assert_eq!(word.form_type().cloned(), None);
            assert_eq!(word.language_marker().cloned(), None);
            assert_eq!(word.part_of_speech, None);
            assert_eq!(
                source.get(
                    word.location.span().expect("located").start()
                        ..word.location.span().expect("located").end()
                ),
                Some(*spelling)
            );
            let errors = ErrorCollector::new();
            let fragment = ChatParser::parse_word(
                &parser,
                spelling,
                word.location.span().expect("located").start(),
                &errors,
            );
            assert!(errors.is_empty(), "fragment: {:?}", errors.to_vec());
            let ParseOutcome::Parsed(fragment) = fragment else {
                panic!("authored word refused: {spelling:?}");
            };
            assert_eq!(fragment.location, word.location);
            assert_eq!(fragment.to_chat(), *spelling);
            assert!(fragment.semantic_eq(word));
        }
        assert_eq!(file.unvalidated_text().into_unvalidated_string(), source);
    }
}

/// Pairing is utterance-wide and independent by delimiter type. Mutations
/// must remove only the reviewed typed marker span, never lexical material.
/// Guards: CA stretch markers pair by kind and mutations delete only the selected source marker.
/// Kind: wire
/// Not a type: Located marker types must still be paired from the actual authored sequence, and each byte mutation must delete exactly its selected occurrence.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn ca_stretch_specs_pair_types_and_delete_only_one_source_bound_marker() {
    use talkbank_model::ErrorCode;
    use talkbank_model::model::{CADelimiterType, TranscriptName, WordContent};

    let parser = TreeSitterParser::new().expect("parser");
    let source_for =
        |name: &str| talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E230/{name}"));
    use CADelimiterType::{Creaky, Faster, HighPitch, Slower, SmileVoice, Softer, Unsure};
    // Each control, its delimiter types in order, and each deletion with the
    // ordinal of the marker it removes. The overlap-point pair is held until
    // W347's kind is settled.
    for (control, types, deletions) in [
        (
            "softer-pair-spans-two-words.cha",
            vec![Softer, Softer],
            vec![
                ("softer-delete-only-the-second-marker.cha", 1),
                ("softer-delete-only-the-first-marker.cha", 0),
            ],
        ),
        (
            "faster-pair-spans-two-words.cha",
            vec![Faster, Faster],
            vec![
                ("faster-delete-only-the-second-marker.cha", 1),
                ("faster-delete-only-the-first-marker.cha", 0),
            ],
        ),
        (
            "unsure-pair-spans-two-words.cha",
            vec![Unsure, Unsure],
            vec![
                ("unsure-delete-only-the-second-marker.cha", 1),
                ("unsure-delete-only-the-first-marker.cha", 0),
            ],
        ),
        (
            "creaky-pair-spans-two-words.cha",
            vec![Creaky, Creaky],
            vec![
                ("creaky-delete-only-the-second-marker.cha", 1),
                ("creaky-delete-only-the-first-marker.cha", 0),
            ],
        ),
        (
            "slower-pair-spans-two-words.cha",
            vec![Slower, Slower],
            vec![
                ("slower-delete-only-the-second-marker.cha", 1),
                ("slower-delete-only-the-first-marker.cha", 0),
            ],
        ),
        (
            "smilevoice-pair-spans-two-words.cha",
            vec![SmileVoice, SmileVoice],
            vec![
                ("smilevoice-delete-only-the-second-marker.cha", 1),
                ("smilevoice-delete-only-the-first-marker.cha", 0),
            ],
        ),
        (
            "highpitch-pair-spans-two-words.cha",
            vec![HighPitch, HighPitch],
            vec![
                ("highpitch-delete-only-the-second-marker.cha", 1),
                ("highpitch-delete-only-the-first-marker.cha", 0),
            ],
        ),
        (
            "different-delimiter-types-pair-independently.cha",
            vec![Softer, Faster, Softer, Faster],
            vec![
                (
                    "delete-only-the-faster-close-from-overlapping-stretches.cha",
                    3,
                ),
                (
                    "delete-only-the-softer-close-from-overlapping-stretches.cha",
                    2,
                ),
            ],
        ),
    ] {
        let source = source_for(control);
        let file = strict_parse(parser.parse_chat_file(&source)).expect("clean paired control");
        let mut markers = Vec::new();
        for utterance in file.utterances() {
            walk_words(
                &utterance.main.content.content,
                None,
                &mut |item| match item {
                    WordItem::Word(word) => {
                        for content in word.content() {
                            if let WordContent::CADelimiter(marker) = content {
                                markers.push((
                                    marker.delimiter_type,
                                    marker.location.span().expect("parsed marker location"),
                                ));
                            }
                        }
                    }
                    WordItem::ReplacedWord(_) | WordItem::Separator(_) => {
                        panic!("ordinary-word control")
                    }
                },
            );
        }
        assert_eq!(
            markers.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(),
            types
        );
        let file = file.align().observe_validation(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            TranscriptName::Anonymous,
        );
        let validation = file.validation_diagnostics();
        assert!(
            talkbank_parser_tests::from_source::beyond_overlap_pairing_warnings(validation)
                .is_empty(),
            "control {control}: {:?}",
            validation
        );
        assert_eq!(file.unvalidated_text().into_unvalidated_string(), source);
        for (mutation, ordinal) in deletions {
            let (kind, span) = markers[ordinal];
            let start = span.start();
            let end = span.end();
            assert_eq!(source.get(start..end), Some(kind.to_symbol()));
            let before = source.get(..start).expect("UTF-8 prefix");
            let after = source.get(end..).expect("UTF-8 suffix");
            let deleted = format!("{before}{after}");
            let mutation_source = source_for(mutation);
            assert_eq!(
                deleted, mutation_source,
                "only the typed marker is removed: {mutation}"
            );
            let mutated = strict_parse(parser.parse_chat_file(&mutation_source))
                .expect("clean mutation parse");
            let mutated = mutated.align().observe_validation(
                talkbank_model::RuleSelection::new(),
                &talkbank_model::NullErrorSink,
                TranscriptName::Anonymous,
            );
            let diagnostics = talkbank_parser_tests::from_source::beyond_overlap_pairing_warnings(
                mutated.validation_diagnostics(),
            );
            assert_eq!(
                diagnostics.len(),
                1,
                "one unpaired occurrence: {mutation}: {diagnostics:?}"
            );
            assert_eq!(diagnostics[0].code, ErrorCode::UnbalancedCADelimiter);
            assert_eq!(
                mutated.unvalidated_text().into_unvalidated_string(),
                mutation_source
            );
        }
    }
}

/// Validity belongs to the underline policy, independently of successful
/// pitch decoding. Both deletion mutations retain their authored source.
/// Guards: CA pitch cannot act as an underline delimiter.
/// Kind: wire
/// Not a type: Pitch and underline markers have different typed meanings, while parsing the supplied pitch bytes must preserve that distinction when checking underline balance.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn ca_pitch_does_not_supply_an_underline_boundary() {
    use talkbank_model::ErrorCode;
    use talkbank_model::model::{CAElementType, TranscriptName, WordContent};

    let parser = TreeSitterParser::new().expect("parser");
    for (rule, deletion, code) in [
        (
            "E356",
            "delete-only-the-closing-underline-pair.cha",
            ErrorCode::UnmatchedUnderlineBegin,
        ),
        (
            "E357",
            "delete-only-the-opening-underline-pair.cha",
            ErrorCode::UnmatchedUnderlineEnd,
        ),
    ] {
        // 1 is the legal control, 2 the deletion that leaves one marker.
        for (index, name) in [
            (1, "pitch-and-partial-word-underlining-coexist.cha"),
            (2, deletion),
        ] {
            let source =
                talkbank_parser_tests::repo_paths::spec_example(&format!("rules/{rule}/{name}"));
            let file = strict_parse(parser.parse_chat_file(&source)).expect("clean strict parse");
            let utterance = file.utterances().next().expect("one utterance");
            let mut words = Vec::new();
            walk_words(
                &utterance.main.content.content,
                None,
                &mut |item| match item {
                    WordItem::Word(word) => words.push(word),
                    WordItem::ReplacedWord(_) | WordItem::Separator(_) => {
                        panic!("one ordinary word")
                    }
                },
            );
            assert_eq!(words.len(), 1);
            let word = words[0];
            assert!(
                matches!(word.content().first(), Some(WordContent::CAElement(value))
                if value.element_type == CAElementType::PitchUp)
            );
            assert_eq!(word.cleaned_text(), "rainbow");
            assert_eq!(
                source.get(
                    word.location.span().expect("located").start()
                        ..word.location.span().expect("located").end()
                ),
                Some(word.to_chat().as_str())
            );
            let file = file.align().observe_validation(
                talkbank_model::RuleSelection::new(),
                &talkbank_model::NullErrorSink,
                TranscriptName::Anonymous,
            );
            let validation = file.validation_diagnostics();
            let diagnostics = validation;
            if index == 1 {
                assert!(diagnostics.is_empty(), "legal control: {diagnostics:?}");
            } else {
                assert_eq!(
                    diagnostics.len(),
                    1,
                    "one boundary mutation: {diagnostics:?}"
                );
                assert_eq!(diagnostics[0].code, code);
            }
            assert_eq!(file.unvalidated_text().into_unvalidated_string(), source);
        }
    }
}
