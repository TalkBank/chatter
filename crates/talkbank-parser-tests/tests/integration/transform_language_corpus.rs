//! Language-switch rewrites grounded in authored specs and reference CHAT.
#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::SemanticEq;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::{repo_paths::workspace_root, test_error::strict_parse};
use talkbank_transform::fix_s::rewrite_whole_utterance_language_switches;

/// The reading as text (its words with one space between them), or the
/// token unchanged when Chatter has no reading of it: the spellings below
/// are pinned word for word through it.
fn expanded(token: &str, lang: &str) -> String {
    talkbank_transform::num_words::expand_number(token, lang)
        .map_or_else(|_| token.to_owned(), |spoken| spoken.to_string())
}

// Test concurrency talkbank-parser-tests-transform-language-corpus-isolation: shared reference
// snapshots are immutable. Context overrides use Arc copy-on-write and test-owned state.

// Test state talkbank-parser-tests-transform-language-corpus-state: canonical source files supply
// immutable lexical evidence. Native parser and edited models are local.

/// Guards: Invalid explicit codes remain rejected after language rewriting
/// Kind: policy
/// Not a type: ErrorFreeChatFile admits parse provenance and consumes that proof for editing or
///   validation. Rejected validation owns the same document and findings. LanguageDeclaration
///   retains ordered admitted codes, and closed LanguageResolution distinguishes single-language
///   interpretation from ambiguity. The E519 unknown word-switch code and E255_12 raw codes must retain InvalidLanguageCode
///   and produce no new whole-utterance precode through either native backend.
/// State: [talkbank-parser-tests-transform-language-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-language-corpus-isolation]
#[test]
fn invalid_explicit_language_is_not_promoted_by_rewrite() {
    fn check(parser: &impl talkbank_model::ChatParser) {
        for source in [
            talkbank_parser_tests::repo_paths::spec_example(
                "rules/E519/word-switch-unknown-code.cha",
            ),
            talkbank_parser_tests::repo_paths::spec_example(
                "rules/E255/an-invalid-language-code-cannot-authorize-a-precode-rewrite.cha",
            ),
        ] {
            let sink = talkbank_model::ErrorCollector::new();
            let talkbank_model::ParseOutcome::Parsed(file) =
                parser.parse_chat_file(&source, 0, &sink)
            else {
                panic!("authored syntax must parse");
            };
            let diagnostics = sink.into_vec();
            assert!(diagnostics.is_empty());
            let mut file =
                talkbank_model::ErrorFreeChatFile::admit(talkbank_model::ParseProduct::Built {
                    file,
                    diagnostics,
                })
                .expect("authored syntax parses without error")
                .into_editable();
            let original = file.unvalidated_text().into_unvalidated_string();
            let stats = rewrite_whole_utterance_language_switches(&mut file)
                .expect("structurally admitted declaration");
            assert!(
                stats.is_empty(),
                "invalid code must not become a declaration"
            );
            assert_eq!(file.unvalidated_text().into_unvalidated_string(), original);
            let errors = talkbank_model::ErrorCollector::new();
            assert!(
                file.admit()
                    .expect("recovery-free completed edit")
                    .validated(
                        talkbank_model::RuleSelection::new(),
                        &errors,
                        talkbank_model::model::TranscriptName::Anonymous
                    )
                    .is_err()
            );
            let errors = errors.into_vec();
            assert!(
                errors
                    .iter()
                    .any(|error| error.code == talkbank_model::ErrorCode::InvalidLanguageCode)
            );
            assert!(!errors.iter().any(|error| error.code
                == talkbank_model::ErrorCode::WholeUtteranceLanguageSwitchShouldUsePrecode));
        }
    }
    check(&TreeSitterParser::new().expect("parser"));
    check(&talkbank_parser_re2c::Re2cParser::new());
}

/// Candidate queries and their wire representation serve downstream language
/// selection. An all-candidates query is not the permissive E220 policy, and
/// an unresolved set cannot authorize a language-specific operation.
/// Guards: Canonical language candidates preserve order and wire identity
/// Kind: policy
/// Not a type: Closed LanguageResolution owns Single, Multiple, Ambiguous or Unresolved candidates
///   and preserves their ordered payload. The fixture uses the producing error-free parse and
///   immutable word projections. Six redundant whole-document immutability serialization checks are
///   removed. Six E220 and E504 source cases require exact candidate order, plus versus ampersand
///   display, the unresolved state and the corresponding actual enum JSON representation.
/// State: Read-only authored language sources and local parser/model/JSON observations.
/// Concurrency: No shared mutable state, writes or workers.
#[test]
fn canonical_language_candidates_preserve_order_and_wire_identity() {
    use talkbank_model::alignment::helpers::PositionalDomain;
    use talkbank_model::validation::LanguageResolution;
    use talkbank_transform::extract::extract_words;

    let parser = TreeSitterParser::new().expect("parser");
    for (spec, index, candidates, display, wire) in [
        (
            "spec/rules/E220/mixed-language-candidate-permits-tone-digits.cha",
            1,
            &["eng", "zho"][..],
            "eng+zho",
            serde_json::json!({"Multiple": ["eng", "zho"]}),
        ),
        (
            "spec/rules/E220/replace-the-digit-permitting-mixed-candidate-with-french.cha",
            1,
            &["eng", "fra"][..],
            "eng+fra",
            serde_json::json!({"Multiple": ["eng", "fra"]}),
        ),
        (
            "spec/rules/E220/ambiguous-language-candidate-permits-tone-digits.cha",
            1,
            &["eng", "zho"][..],
            "eng&zho",
            serde_json::json!({"Ambiguous": ["eng", "zho"]}),
        ),
        (
            "spec/rules/E220/replace-the-digit-permitting-ambiguous-candidate-with-french.cha",
            1,
            &["eng", "fra"][..],
            "eng&fra",
            serde_json::json!({"Ambiguous": ["eng", "fra"]}),
        ),
        (
            "spec/rules/E504/required-headers-present.cha",
            0,
            &["eng"][..],
            "eng",
            serde_json::json!({"Single": "eng"}),
        ),
        (
            "spec/rules/E504/no-languages-header.cha",
            0,
            &[][..],
            "<unresolved>",
            serde_json::json!("Unresolved"),
        ),
    ] {
        let source = std::fs::read_to_string(workspace_root().join(spec))
            .expect("canonical language-policy specimen");
        let file = strict_parse(parser.parse_chat_file(&source)).expect("spec syntax parses");
        let extracted = extract_words(&file, PositionalDomain::Mor);
        assert_eq!(extracted.len(), 1, "{spec}");
        let declaration = file.language_declaration();
        let default = match declaration {
            Ok(codes) => Some(codes.primary()),
            Err(_) => None,
        };
        let outcome =
            extracted[0].words[index].resolve_language_with_declaration(default, declaration);
        assert!(
            outcome.diagnostics.is_empty(),
            "{spec}: {:?}",
            outcome.diagnostics
        );
        let resolution = outcome.resolution;
        assert_eq!(
            resolution
                .languages()
                .iter()
                .map(|code| code.as_str())
                .collect::<Vec<_>>(),
            candidates,
            "candidate order: {spec}"
        );
        assert_eq!(resolution.as_display_string(), display, "{spec}");
        // The explicit unresolved state survives the wire and remains observable.
        assert_eq!(
            matches!(resolution, LanguageResolution::Unresolved),
            candidates.is_empty()
        );
        let serialized = serde_json::to_value(&resolution).expect("resolution serializes");
        assert_eq!(serialized, wire, "{spec}");
        let restored: LanguageResolution =
            serde_json::from_value(serialized).expect("wire roundtrip");
        assert_eq!(restored, resolution, "{spec}");
    }
}

/// Guards: English numeric spellings match authored expansion controls and retain digit invalidity
/// Kind: transcript
/// Not a type: The source owner retains syntax admission, while forty-four numeral forms and already-spelled words exercise concrete expansion and E220 policies outside that admission guarantee.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_english_number_spelling_matches_authored_controls() {
    use talkbank_model::alignment::helpers::PositionalDomain;
    use talkbank_model::model::TranscriptName;
    use talkbank_model::{ErrorCode, ErrorCollector};
    use talkbank_transform::extract::extract_words;

    let parser = TreeSitterParser::new().expect("parser");
    let source = std::fs::read_to_string(
        workspace_root().join("corpus/reference/word-features/english-number-spelling.cha"),
    )
    .expect("authored English number controls");
    let parsed = strict_parse(parser.parse_chat_file(&source)).expect("reference parses");
    let errors = ErrorCollector::new();
    let admitted = parsed
        .align()
        .validated(
            talkbank_model::RuleSelection::new(),
            &errors,
            TranscriptName::Anonymous,
        )
        .expect("written controls are valid CHAT");
    assert!(errors.is_empty());
    let controls = extract_words(admitted.document(), PositionalDomain::Mor);

    let input_source =
        std::fs::read_to_string(workspace_root().join(
            "spec/rules/E220/numeric-cardinal-ordinal-and-decade-tokens-require-written-p.cha",
        ))
        .expect("canonical numeric-form specimen");
    let input =
        strict_parse(parser.parse_chat_file(&input_source)).expect("numeric forms retain syntax");
    let input = input.align().observe_validation(
        talkbank_model::RuleSelection::new(),
        &talkbank_model::NullErrorSink,
        TranscriptName::Anonymous,
    );
    let refusal = input
        .validation_result()
        .expect_err("English suffixes do not license digits");
    let extracted = extract_words(&input, PositionalDomain::Mor);
    assert_eq!(extracted.len(), 1);
    assert_eq!(controls.len(), 44);
    assert_eq!(extracted[0].words.len(), controls.len());
    assert_eq!(
        refusal
            .diagnostics()
            .iter()
            .filter(|error| error.code == ErrorCode::IllegalDigits)
            .count(),
        controls.len()
    );
    for (numeral, control) in extracted[0].words.iter().zip(&controls) {
        for word in &control.words {
            assert_eq!(
                expanded(word.text.as_str(), "eng"),
                word.text.as_str(),
                "already written reference words must not be reshaped",
            );
        }
        let expected = control
            .words
            .iter()
            .map(|word| word.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            expanded(numeral.text.as_str(), "eng"),
            expected,
            "authored generation control for {}",
            numeral.text
        );
    }
    assert_eq!(
        admitted
            .document()
            .unvalidated_text()
            .into_unvalidated_string(),
        source
    );
    assert_eq!(
        input.unvalidated_text().into_unvalidated_string(),
        input_source,
        "lookup must not repair its evidence"
    );
}

/// Guards: Chinese tone and homonym digits remain lexical under their declared language
/// Kind: transcript
/// Not a type: The retained declaration supplies one language context, while the actual ma1 and homonym tokens must still resolve to Chinese and remain unchanged by number expansion.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn number_language_controls() {
    use talkbank_model::ErrorCollector;
    use talkbank_model::alignment::helpers::PositionalDomain;
    use talkbank_model::model::TranscriptName;
    use talkbank_model::validation::LanguageResolution;
    use talkbank_transform::extract::extract_words;

    let source = std::fs::read_to_string(
        workspace_root()
            .join("spec/rules/E220/tone-and-homonym-digits-retain-their-language-exemption.cha"),
    )
    .expect("canonical legal tone and homonym controls");
    let parser = TreeSitterParser::new().expect("parser");
    let parsed = strict_parse(parser.parse_chat_file(&source)).expect("control syntax");
    let errors = ErrorCollector::new();
    let admitted = parsed
        .align()
        .validated(
            talkbank_model::RuleSelection::new(),
            &errors,
            TranscriptName::Anonymous,
        )
        .expect("lexical digits are legal under the declared language");
    assert!(errors.is_empty());
    let file = admitted.document();
    let declaration = file.language_declaration().expect("admitted declaration");
    let extracted = extract_words(file, PositionalDomain::Mor);
    assert_eq!(extracted.len(), 1);
    assert_eq!(extracted[0].words.len(), 2);
    for (word, expected) in extracted[0].words.iter().zip(["ma1", "本1"]) {
        assert_eq!(word.text.as_str(), expected);
        let language = word.resolve_language(Some(declaration.primary()), declaration);
        assert!(language.diagnostics.is_empty());
        let LanguageResolution::Single(language) = language.resolution else {
            panic!("control supplies one unambiguous language");
        };
        assert_eq!(language.as_str(), "zho");
        assert_eq!(expanded(word.text.as_str(), language.as_str()), expected);
    }
    assert_eq!(
        file.unvalidated_text().into_unvalidated_string(),
        source,
        "lookup must preserve its evidence"
    );
}

#[path = "currency_number_corpus.rs"]
mod currency_contracts;

#[path = "spanish_number_corpus.rs"]
mod spanish_number_contracts;

/// Exact lexical entries are distinct from permission to compose larger numbers.
/// Guards: French and German expansion tables retain authored phrases and unsupported input
/// Kind: transcript
/// Not a type: The borrowed declaration avoids rediscovery, while table values, case-insensitive language selection and refusal to reinterpret unsupported scale phrases remain runtime spelling policies.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_table_cardinals_preserve_authored_lexical_controls() {
    use talkbank_model::ErrorCollector;
    use talkbank_model::alignment::helpers::PositionalDomain;
    use talkbank_model::model::TranscriptName;
    use talkbank_model::validation::LanguageResolution;
    use talkbank_transform::extract::extract_words;

    let parser = TreeSitterParser::new().expect("parser");
    for (language, filename) in [
        ("fra", "french-number-spelling.cha"),
        ("deu", "german-number-spelling.cha"),
    ] {
        let source = std::fs::read_to_string(
            workspace_root()
                .join("corpus/reference/word-features")
                .join(filename),
        )
        .expect("authored cardinal controls");
        let file = strict_parse(parser.parse_chat_file(&source)).expect("reference parses");
        let errors = ErrorCollector::new();
        let admitted = file
            .align()
            .validated(
                talkbank_model::RuleSelection::new(),
                &errors,
                TranscriptName::Anonymous,
            )
            .expect("written cardinals validate");
        assert!(errors.is_empty());
        let declaration = admitted
            .document()
            .language_declaration()
            .expect("admitted declaration");
        let controls = extract_words(admitted.document(), PositionalDomain::Mor);
        let numerals = ["0", "21", "100", "200", "1000", "10000"];
        assert_eq!(controls.len(), numerals.len());
        for (numeral, control) in numerals.into_iter().zip(controls) {
            assert!(!control.words.is_empty());
            let expected = control
                .words
                .iter()
                .map(|word| word.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            assert_eq!(
                expanded(numeral, language),
                expected,
                "{language} {numeral}"
            );
            assert_eq!(expanded(numeral, &language.to_ascii_uppercase()), expected);
            for word in &control.words {
                let resolved = word.resolve_language(Some(declaration.primary()), declaration);
                assert!(resolved.diagnostics.is_empty());
                let LanguageResolution::Single(actual) = resolved.resolution else {
                    panic!("control must carry one language");
                };
                assert_eq!(actual.as_str(), language);
                assert_eq!(expanded(word.text.as_str(), language), word.text.as_str());
            }
        }
        assert_eq!(
            admitted
                .document()
                .unvalidated_text()
                .into_unvalidated_string(),
            source
        );
        // A complete table phrase (10000) is not a scale unit for 100000.
        // Unsupported generation must preserve the entire caller-supplied token.
        for input in [
            "100000",
            "$100000",
            "100000€",
            "21-100000",
            "21\u{2014}100000",
            "100000-year-old",
        ] {
            assert_eq!(expanded(input, language), input);
        }
    }
}

/// Guards: Mandarin numeric forms match authored single-word expansions without repairing evidence
/// Kind: transcript
/// Not a type: The retained source and declaration identify each numeral, while the ten authored spellings and bare-digit refusals require observing concrete expansion and validation results.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_mandarin_number_spelling_matches_authored_controls() {
    use talkbank_model::alignment::helpers::PositionalDomain;
    use talkbank_model::model::TranscriptName;
    use talkbank_model::validation::LanguageResolution;
    use talkbank_model::{ErrorCode, ErrorCollector};
    use talkbank_transform::extract::extract_words;
    let source = std::fs::read_to_string(
        workspace_root().join("corpus/reference/word-features/mandarin-number-spelling.cha"),
    )
    .expect("authored number controls");
    let parser = TreeSitterParser::new().expect("parser");
    let parsed = strict_parse(parser.parse_chat_file(&source)).expect("reference parses");
    let errors = ErrorCollector::new();
    let admitted = parsed
        .align()
        .validated(
            talkbank_model::RuleSelection::new(),
            &errors,
            TranscriptName::Anonymous,
        )
        .expect("written controls are valid CHAT");
    assert!(errors.to_vec().is_empty());
    let file = admitted.document();
    let controls = extract_words(file, PositionalDomain::Mor);
    let input_source = std::fs::read_to_string(
        workspace_root().join("spec/rules/E220/mandarin-bare-numeral-words.cha"),
    )
    .expect("canonical bare numeral spec");
    let input =
        strict_parse(parser.parse_chat_file(&input_source)).expect("numerals retain valid syntax");
    let input = input.align().observe_validation(
        talkbank_model::RuleSelection::new(),
        &talkbank_model::NullErrorSink,
        TranscriptName::Anonymous,
    );
    let refusal = input
        .validation_result()
        .expect_err("tone-digit exemption cannot admit bare numerals");
    assert_eq!(
        refusal
            .diagnostics()
            .iter()
            .filter(|error| error.code == ErrorCode::IllegalDigits)
            .count(),
        10
    );
    let declaration = input.language_declaration().expect("admitted declaration");
    let extracted = extract_words(&input, PositionalDomain::Mor);
    assert_eq!(extracted.len(), 1);
    assert_eq!(extracted[0].words.len(), controls.len());
    assert_eq!(controls.len(), 10);
    for (numeral, control) in extracted[0].words.iter().zip(&controls) {
        assert_eq!(control.words.len(), 1);
        let language = numeral.resolve_language(Some(declaration.primary()), declaration);
        assert!(language.diagnostics.is_empty());
        let LanguageResolution::Single(language) = language.resolution else {
            panic!("reference supplies one unambiguous numeral language");
        };
        assert_eq!(
            expanded(numeral.text.as_str(), language.as_str()),
            control.words[0].text.as_str(),
            "authored spelling of {}",
            numeral.text
        );
    }
    assert_eq!(
        file.unvalidated_text().into_unvalidated_string(),
        source,
        "generation lookup must not edit the transcript"
    );
    assert_eq!(
        input.unvalidated_text().into_unvalidated_string(),
        input_source,
        "invalid input is evidence, not automatically repaired"
    );
}

/// Guards: Cantonese expansion follows the destination declaration and authored traditional script
/// Kind: transcript
/// Not a type: An immutable destination declaration fixes language identity, while the generated traditional-character spellings for the ten supplied numbers remain semantic output choices.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_cantonese_number_spelling_uses_traditional_script() {
    use talkbank_model::ErrorCollector;
    use talkbank_model::alignment::helpers::PositionalDomain;
    use talkbank_model::model::TranscriptName;
    use talkbank_model::validation::LanguageResolution;
    use talkbank_transform::extract::extract_words;

    let parser = TreeSitterParser::new().expect("parser");
    let source = std::fs::read_to_string(
        workspace_root().join("corpus/reference/word-features/cantonese-number-spelling.cha"),
    )
    .expect("authored traditional-script controls");
    let parsed = strict_parse(parser.parse_chat_file(&source)).expect("reference parses");
    let errors = ErrorCollector::new();
    let admitted = parsed
        .align()
        .validated(
            talkbank_model::RuleSelection::new(),
            &errors,
            TranscriptName::Anonymous,
        )
        .expect("written controls validate");
    assert!(errors.is_empty());
    let file = admitted.document();
    let declaration = file.language_declaration().expect("admitted declaration");
    let controls = extract_words(file, PositionalDomain::Mor);
    let numeric_source = std::fs::read_to_string(
        workspace_root().join("spec/rules/E220/mandarin-bare-numeral-words.cha"),
    )
    .expect("canonical numeral spec");
    let input = strict_parse(parser.parse_chat_file(&numeric_source)).expect("numeral syntax");
    let numerals = extract_words(&input, PositionalDomain::Mor);
    assert_eq!(numerals.len(), 1);
    assert_eq!(controls.len(), 10);
    assert_eq!(numerals[0].words.len(), controls.len());
    for (numeral, control) in numerals[0].words.iter().zip(&controls) {
        assert_eq!(control.words.len(), 1);
        // The destination transcript supplies the generation language. The
        // invalid numeric source remains evidence, not a validated input.
        let language = control.words[0].resolve_language(Some(declaration.primary()), declaration);
        assert!(language.diagnostics.is_empty());
        let LanguageResolution::Single(language) = language.resolution else {
            panic!("reference must supply one generation language");
        };
        assert_eq!(language.as_str(), "yue");
        assert_eq!(
            expanded(numeral.text.as_str(), language.as_str()),
            control.words[0].text.as_str(),
            "{}",
            numeral.text
        );
    }
    assert_eq!(file.unvalidated_text().into_unvalidated_string(), source);
    assert_eq!(
        input.unvalidated_text().into_unvalidated_string(),
        numeric_source
    );
}

/// Guards: Unsupported numeric lexical values preserve original words
/// Kind: policy
/// Not a type: ErrorFreeChatFile admits parse provenance and consumes that proof for editing or
///   validation. Rejected validation owns the same document and findings. LanguageDeclaration
///   retains ordered admitted codes, and closed LanguageResolution distinguishes single-language
///   interpretation from ambiguity. English, Mandarin, Cantonese and Spanish overflow specimens
///   must retain IllegalDigits and exact unchanged expansion strings after rejected validation.
/// State: [talkbank-parser-tests-transform-language-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-language-corpus-isolation]
#[test]
fn numeric_overflow_specs_preserve_unsupported_lexical_input() {
    use talkbank_model::alignment::helpers::PositionalDomain;
    use talkbank_model::model::TranscriptName;
    use talkbank_model::validation::LanguageResolution;
    use talkbank_model::{ErrorCode, ErrorCollector};
    use talkbank_transform::extract::extract_words;

    let parser = TreeSitterParser::new().expect("parser");
    for (example, expected_language, expected_words) in [
        (
            "english-unsupported-ranges-preserve-bare-ordinal-decade-and.cha",
            "eng",
            20,
        ),
        ("mandarin-bare-numeral-beyond-machine-range.cha", "zho", 1),
        ("cantonese-bare-numeral-beyond-machine-range.cha", "yue", 1),
        ("spanish-bare-numeral-beyond-machine-range.cha", "spa", 1),
    ] {
        let source =
            talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E220/{example}"));
        let file =
            strict_parse(parser.parse_chat_file(&source)).expect("overflow is not syntax loss");
        let failure = file
            .align()
            .validated(
                talkbank_model::RuleSelection::new(),
                &ErrorCollector::new(),
                TranscriptName::Anonymous,
            )
            .expect_err("overflow does not license digits");
        let file = failure.document();
        assert!(!failure.has_incomplete_parse());
        assert_eq!(failure.diagnostics().len(), expected_words);
        assert!(
            failure
                .diagnostics()
                .iter()
                .all(|error| error.code == ErrorCode::IllegalDigits)
        );
        let turns = extract_words(file, PositionalDomain::Mor);
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].words.len(), expected_words);
        for word in &turns[0].words {
            let resolved = word.resolve_language(
                Some(
                    file.language_declaration()
                        .expect("admitted declaration")
                        .primary(),
                ),
                file.language_declaration().expect("admitted declaration"),
            );
            assert!(resolved.diagnostics.is_empty());
            let LanguageResolution::Single(language) = resolved.resolution else {
                panic!("spec supplies one generation language");
            };
            assert_eq!(language.as_str(), expected_language);
            assert_eq!(
                expanded(word.text.as_str(), language.as_str()),
                word.text.as_str(),
                "unsupported generation must preserve the complete lexical value"
            );
        }
        assert_eq!(file.unvalidated_text().into_unvalidated_string(), source);
    }
}

/// Guards: Extraction preserves each governing language and positional domain
/// Kind: policy
/// Not a type: ErrorFreeChatFile admits parse provenance and consumes that proof for editing or
///   validation. Rejected validation owns the same document and findings. LanguageDeclaration
///   retains ordered admitted codes, and closed LanguageResolution distinguishes single-language
///   interpretation from ambiguity. The two E220 enclosing-language examples' scoped words and comma must retain utterance,
///   span or own-language precedence in MOR, PHO and SIN domains.
/// State: [talkbank-parser-tests-transform-language-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-language-corpus-isolation]
#[test]
fn scoped_language_specs_preserve_extracted_governors() {
    use talkbank_model::alignment::helpers::PositionalDomain;
    use talkbank_model::validation::{GoverningMarkKind, LanguageResolution};
    use talkbank_transform::extract::extract_words;

    let parser = TreeSitterParser::new().expect("parser");
    for (example, enclosing) in [
        (
            "rules/E220/enclosing-language-governs-a-word-and-comma-while-an-own-mar.cha",
            "zho",
        ),
        (
            "rules/E220/replace-the-enclosing-language-without-changing-the-own-mark.cha",
            "eng",
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let file = strict_parse(parser.parse_chat_file(&source)).expect("spec syntax parses");
        for domain in [
            PositionalDomain::Mor,
            PositionalDomain::Pho,
            PositionalDomain::Sin,
        ] {
            let extracted = extract_words(&file, domain);
            assert_eq!(extracted.len(), 1);
            let mut expected = vec![
                ("hello", GoverningMarkKind::Utterance, "eng"),
                ("ma1", GoverningMarkKind::Span, enclosing),
            ];
            if domain == PositionalDomain::Mor {
                expected.push((",", GoverningMarkKind::Span, enclosing));
            }
            expected.push(("ma2", GoverningMarkKind::Own, "yue"));
            assert_eq!(extracted[0].words.len(), expected.len(), "{domain:?}");
            for (word, (text, kind, code)) in extracted[0].words.iter().zip(expected) {
                assert_eq!(word.text.as_str(), text);
                assert_eq!(word.language_kind(), kind, "{text}");
                let outcome = word.resolve_language(
                    Some(
                        file.language_declaration()
                            .expect("admitted declaration")
                            .primary(),
                    ),
                    file.language_declaration().expect("admitted declaration"),
                );
                assert!(
                    outcome.diagnostics.is_empty(),
                    "{text}: {:?}",
                    outcome.diagnostics
                );
                let LanguageResolution::Single(language) = outcome.resolution else {
                    panic!("explicit or inherited single language for {text}");
                };
                assert_eq!(language.as_str(), code, "{example} {domain:?} {text}");
            }
        }
    }
}

/// Domain selection is a wire/semantic policy, not an index invariant. These
/// authored outputs do not call the selection helper to predict its answer.
/// Guards: Extraction preserves authored replacement and spoken-domain differences
/// Kind: policy
/// Not a type: ErrorFreeChatFile admits parse provenance and consumes that proof for editing or
///   validation. Rejected validation owns the same document and findings. LanguageDeclaration
///   retains ordered admitted codes, and closed LanguageResolution distinguishes single-language
///   interpretation from ambiguity. Canonical replacements, separators and retraces must yield the
///   independently authored word sequences in each positional domain.
/// State: [talkbank-parser-tests-transform-language-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-language-corpus-isolation]
#[test]
fn reference_extraction_selects_replacements_and_spoken_retraces() {
    use talkbank_model::alignment::helpers::PositionalDomain;
    use talkbank_transform::extract::extract_words;

    let parser = TreeSitterParser::new().expect("parser");
    for (relative, mor, spoken) in [
        (
            "annotation/errors-and-replacements.cha",
            vec![
                "whenn is it",
                "rocking+horse",
                "when+ever will you go",
                "this is child speaking",
                "this is child speaking",
                "this is a+er b speaking",
                "this is child speaking",
                "this child speaking",
                "this is speaking",
            ],
            vec![
                "whenn is it",
                "rocking+house",
                "when+ever will you go",
                "this is child speaking",
                "this is child speaking",
                "this is child speaking",
                "this is child speaking",
                "this is child speaking",
                "this is child speaking",
            ],
        ),
        (
            "content/separators.cha",
            vec![
                "well , I think so",
                "it was lowering concrete girders off a lorry „ wasn't it",
                "it was lowering concrete girders off a lorry ‡ wasn't it",
            ],
            vec![
                "well I think so",
                "it was lowering concrete girders off a lorry wasn't it",
                "it was lowering concrete girders off a lorry wasn't it",
            ],
        ),
        (
            "annotation/retrace.cha",
            vec![
                "I want that",
                "the the cat ran",
                "I want give me that",
                "an",
                "the the magazine is here",
                "kitty is nice",
                "later in the day",
                "female",
                "dog",
                "dog",
                "the dog",
                "and now",
                "and now",
            ],
            vec![
                "I I want that",
                "the dog the cat ran",
                "I want the give me that",
                "ana an",
                "the book the magazine is here",
                "tika@u kitty is nice",
                "lɛɾɪ@u later in the day",
                "male male",
                "dog dog",
                "dog dog",
                "the dog the dog",
                "then and now",
                "then and now",
            ],
        ),
    ] {
        let source =
            std::fs::read_to_string(workspace_root().join("corpus/reference").join(relative))
                .expect("canonical extraction reference");
        let file = strict_parse(parser.parse_chat_file(&source)).expect("reference parses");
        for domain in [
            PositionalDomain::Mor,
            PositionalDomain::Pho,
            PositionalDomain::Sin,
        ] {
            let extracted = extract_words(&file, domain);
            let actual: Vec<_> = extracted
                .iter()
                .map(|utterance| {
                    utterance
                        .words
                        .iter()
                        .map(|word| word.raw_text.as_str())
                        .collect::<Vec<_>>()
                })
                .collect();
            let expected: Vec<_> = if domain == PositionalDomain::Mor {
                &mor
            } else {
                &spoken
            }
            .iter()
            .map(|line| line.split_whitespace().collect::<Vec<_>>())
            .collect();
            assert_eq!(actual, expected, "{relative} {domain:?}");
        }
    }
}

/// Guards: replacement extraction preserves categories while reporting separate validity findings.
/// Kind: wire
/// Not a type: Typed extraction can preserve a replacement category even when that category's concrete placement violates CHAT, so the separate diagnostic verdict must remain observable.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn replacement_category_specs_keep_extraction_distinct_from_validity() {
    use talkbank_model::ErrorCode;
    use talkbank_model::alignment::helpers::PositionalDomain;
    use talkbank_model::model::TranscriptName;
    use talkbank_transform::extract::extract_words;
    enum Admission {
        Valid,
        Invalid(ErrorCode),
    }

    let parser = TreeSitterParser::new().expect("parser");
    for (fixture, admission, mor, spoken) in [
        (
            "rules/E387/replacement-on-a-fragment.cha",
            Admission::Invalid(ErrorCode::ReplacementOnFragment),
            "dog",
            "",
        ),
        (
            "rules/E387/a-fragment-on-its-own.cha",
            Admission::Valid,
            "dog",
            "&+ba dog",
        ),
        (
            "rules/E388/replacement-on-a-nonword.cha",
            Admission::Invalid(ErrorCode::ReplacementOnNonword),
            "um",
            "",
        ),
        (
            "rules/E388/a-nonword-on-its-own.cha",
            Admission::Valid,
            "dog",
            "&~um dog",
        ),
        (
            "rules/E389/replacement-on-a-filler.cha",
            Admission::Invalid(ErrorCode::ReplacementOnFiller),
            "and",
            "",
        ),
        (
            "rules/E389/a-filler-on-its-own.cha",
            Admission::Valid,
            "dog",
            "&-um dog",
        ),
        (
            "rules/E390/a-replacement-holding-an-omitted-word.cha",
            Admission::Invalid(ErrorCode::ReplacementContainsOmission),
            "",
            "went",
        ),
        (
            "rules/E390/an-omitted-word-on-its-own.cha",
            Admission::Valid,
            "home",
            "home",
        ),
        (
            "rules/E391/a-replacement-holding-untranscribed-material.cha",
            Admission::Invalid(ErrorCode::ReplacementContainsUntranscribed),
            "",
            "went",
        ),
        (
            "rules/E391/untranscribed-material-on-its-own.cha",
            Admission::Valid,
            "went home",
            "went xxx home",
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(fixture);
        let file = strict_parse(parser.parse_chat_file(&source)).expect("spec syntax parses");
        let file = file.align().observe_validation(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            TranscriptName::Anonymous,
        );
        let errors = file.validation_diagnostics();
        let diagnostics = errors;
        match admission {
            Admission::Valid => assert!(diagnostics.is_empty(), "{fixture}: {diagnostics:?}"),
            Admission::Invalid(code) => assert!(
                diagnostics.iter().any(|error| error.code == code),
                "extraction must not imply validity: {fixture}: {diagnostics:?}"
            ),
        }
        for domain in [
            PositionalDomain::Mor,
            PositionalDomain::Pho,
            PositionalDomain::Sin,
        ] {
            let extracted = extract_words(&file, domain);
            assert_eq!(extracted.len(), 1);
            let actual: Vec<_> = extracted[0]
                .words
                .iter()
                .map(|word| word.raw_text.as_str())
                .collect();
            let expected: Vec<_> = if domain == PositionalDomain::Mor {
                mor
            } else {
                spoken
            }
            .split_whitespace()
            .collect();
            assert_eq!(actual, expected, "{fixture} {domain:?}");
        }
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "extraction is not repair"
        );
    }
}

/// Guards: semicolon inputs retain their typed invalidity, exact diagnostic span and extraction.
/// Kind: wire
/// Not a type: The semicolon can be retained as a typed source element, while its actual main-tier placement determines the invalidity and exact diagnostic byte span.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn semicolon_specs_preserve_typed_invalidity_and_extraction() {
    use talkbank_model::alignment::helpers::PositionalDomain;
    use talkbank_model::model::TranscriptName;
    use talkbank_model::{ErrorCode, Span};
    use talkbank_transform::extract::extract_words;
    let parser = TreeSitterParser::new().expect("parser");
    /// What each example holds: the comma control, or a semicolon (the
    /// first written where the control has its comma).
    #[derive(PartialEq)]
    enum Separator {
        Comma,
        SemicolonForTheComma,
        Semicolon,
    }
    for (example, separator) in [
        ("rules/E769/comma-control.cha", Separator::Comma),
        (
            "rules/E769/replace-the-comma-with-a-semicolon.cha",
            Separator::SemicolonForTheComma,
        ),
        (
            "rules/E769/a-nested-group-does-not-license-a-semicolon.cha",
            Separator::Semicolon,
        ),
        (
            "rules/E769/retraced-material-still-reports-a-semicolon.cha",
            Separator::Semicolon,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let file = strict_parse(parser.parse_chat_file(&source)).expect("legacy separator parses");
        let file = file.align().observe_validation(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            TranscriptName::Anonymous,
        );
        let errors = file.validation_diagnostics();
        let diagnostics = errors;
        if separator == Separator::Comma {
            assert!(diagnostics.is_empty(), "{diagnostics:?}");
        } else {
            assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
            assert_eq!(diagnostics[0].code, ErrorCode::SemicolonOnMainTier);
            let start = source.find(';').expect("authored semicolon");
            assert_eq!(
                diagnostics[0].location.span().expect("located diagnostic"),
                Span::new(start, start + 1)
            );
        }
        if separator == Separator::SemicolonForTheComma {
            for domain in [
                PositionalDomain::Mor,
                PositionalDomain::Pho,
                PositionalDomain::Sin,
            ] {
                let extracted = extract_words(&file, domain);
                let raw: Vec<_> = extracted[0]
                    .words
                    .iter()
                    .map(|word| word.raw_text.as_str())
                    .collect();
                assert_eq!(raw, ["one", "two"], "non-tag punctuation is not a word");
            }
        }
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "diagnosis and extraction must preserve source"
        );
    }
}

/// Guards: authored language assignments determine counts and switching queries.
/// Kind: wire
/// Not a type: DocumentLanguages privately binds one actual declaration and completed word
///   observations to an immutable document. The source bytes still decide precedence, switching,
///   exact counts and unresolved assignments across E249 and E504. Imported uppercase language
///   spellings retain their independent lexical-validation contract.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn authored_language_assignments_drive_counts_and_switching_queries() {
    use talkbank_model::ErrorCollector;
    use talkbank_model::model::{LanguageCode, WordLanguages};
    use talkbank_model::validation::{Validate, ValidationContext};

    let parser = TreeSitterParser::new().expect("parser");
    for (relative, expected) in [
        (
            "corpus/reference/content/language-switching.cha",
            vec![
                (false, vec![("zho", 3)], 0),
                (true, vec![("eng", 4), ("zho", 1)], 0),
                (true, vec![("eng", 4), ("zho", 1)], 0),
                (true, vec![("eng", 5), ("fra", 1), ("zho", 1)], 0),
                (
                    true,
                    vec![("eng", 4), ("fra", 1), ("spa", 1), ("zho", 1)],
                    0,
                ),
                (true, vec![("eng", 1), ("zho", 1)], 0),
                // The quick-uptake linker carries no word-language count;
                // the explicit precode assigns all three authored words to zho.
                (false, vec![("zho", 3)], 0),
            ],
        ),
        (
            "spec/rules/E504/no-languages-header-with-language-marker.cha",
            vec![(false, vec![("spa", 1)], 1)],
        ),
        (
            "spec/rules/E249/bare-shortcuts-toggle-in-both-declared-language-contexts.cha",
            vec![
                (true, vec![("eng", 1), ("spa", 1)], 0),
                (true, vec![("eng", 1), ("spa", 1)], 0),
            ],
        ),
        (
            "spec/rules/E249/delete-the-language-declaration-from-the-bilingual-control.cha",
            vec![(false, vec![], 2), (false, vec![("spa", 1)], 1)],
        ),
        (
            "spec/rules/E249/remove-the-secondary-declaration-without-changing-the-shortc.cha",
            vec![(false, vec![("eng", 1)], 1), (false, vec![("spa", 1)], 1)],
        ),
        (
            "spec/rules/E249/change-the-secondary-precode-to-an-undeclared-language.cha",
            vec![
                (true, vec![("eng", 1), ("spa", 1)], 0),
                (false, vec![("fra", 1)], 1),
            ],
        ),
    ] {
        let source = std::fs::read_to_string(workspace_root().join(relative))
            .expect("canonical language evidence");
        let file = strict_parse(parser.parse_chat_file(&source)).expect("syntax parses");
        let original_chat = file.unvalidated_text().into_unvalidated_string();
        let declared_languages = file.language_declaration().map(|codes| codes.to_owned());
        for language in declared_languages.iter().flat_map(|codes| codes.iter()) {
            let errors = ErrorCollector::new();
            language.validate(&ValidationContext::default(), &errors);
            assert!(errors.is_empty(), "authored language-code control");
            // JSON import retains the supplied spelling; it does not silently
            // normalize a caller's uppercase code into an admitted language.
            let wire = serde_json::to_value(language).expect("language wire");
            let uppercase = wire.as_str().expect("language string").to_ascii_uppercase();
            let imported: LanguageCode = serde_json::from_value(serde_json::json!(uppercase))
                .expect("lexical import precedes language validation");
            let errors = ErrorCollector::new();
            imported.validate(&ValidationContext::default(), &errors);
            let findings = errors.into_vec();
            assert_eq!(findings.len(), 1);
            assert_eq!(
                findings[0].code,
                talkbank_model::ErrorCode::InvalidLanguageCode
            );
            assert_eq!(imported.as_str(), uppercase);
        }
        let mut actual = Vec::new();
        let observation = file.analyze_languages();
        assert_eq!(observation.declaration(), file.language_declaration());
        for utterance in observation.utterances() {
            let metadata = utterance.metadata();
            let mut counts: Vec<_> = metadata
                .count_by_language()
                .into_iter()
                .map(|(code, count)| (code.as_str().to_owned(), count))
                .collect();
            counts.sort();
            let unresolved = metadata
                .word_languages
                .iter()
                .filter(|info| matches!(info.languages, WordLanguages::Unresolved))
                .count();
            actual.push((metadata.is_code_switching(), counts, unresolved));
        }
        let expected: Vec<_> = expected
            .into_iter()
            .map(|(switching, counts, unresolved)| {
                (
                    switching,
                    counts
                        .into_iter()
                        .map(|(code, count)| (code.to_owned(), count))
                        .collect::<Vec<_>>(),
                    unresolved,
                )
            })
            .collect();
        assert_eq!(actual, expected, "{relative}");
        assert_eq!(
            file.language_declaration(),
            declared_languages
                .as_ref()
                .map(talkbank_model::DeclaredLanguages::as_ref)
                .map_err(|error| *error),
            "metadata must not rewrite declarations"
        );
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            original_chat,
            "metadata must not rewrite CHAT"
        );
        // Computing metadata for E504 does not supply its missing declaration
        // or turn unresolved words into assignments from the ID header.
    }
}

/// Guards: whole-utterance language rewriting matches its authored control and reaches a fixed point.
/// Kind: policy
/// Not a type: Validated parser results and owned edits prevent stale alignment claims.
///   The authored controls still determine which markers move to the precode, and that a switch
///   back to the primary language removes the precode instead of writing one W780 warns about.
///   Both backends must reparse the emitted transcript and reach the same fixed point.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn whole_utterance_rewrite_matches_authored_spec_controls() {
    fn check(parser: &impl talkbank_model::ChatParser) {
        use talkbank_model::SourceParseAttempt;

        for (input, output) in [
            (
                "rules/E255/two-word-whole-utterance-switch.cha",
                "rules/E255/two-word-switch-expressed-by-the-utterance-precode.cha",
            ),
            (
                "rules/E255/mixed-explicit-and-shortcut.cha",
                "rules/E255/two-word-switch-expressed-by-the-utterance-precode.cha",
            ),
            (
                "rules/E255/single-word-switch.cha",
                "rules/E255/single-word-switch-expressed-by-the-utterance-precode.cha",
            ),
            (
                "rules/E255/grouped-replaced-and-filler-words-share-the-whole-utterance.cha",
                "rules/E255/the-precode-covers-grouped-replaced-and-filler-words.cha",
            ),
            (
                "rules/E255/uniform-explicit-markers-require-the-same-rewrite-as-shortcu.cha",
                "rules/E255/uniform-explicit-language-rewritten-as-a-precode.cha",
            ),
            // A switch back to the primary language drops the precode rather
            // than writing the redundant `[- eng]` that W780 warns about.
            (
                "rules/E255/every-word-switches-back-to-the-file-language.cha",
                "rules/E255/the-file-language-needs-no-precode.cha",
            ),
        ] {
            let source = talkbank_parser_tests::repo_paths::spec_example(input);
            let target = talkbank_parser_tests::repo_paths::spec_example(output);
            let mut actual = SourceParseAttempt::parse(parser, &source)
                .admit()
                .expect("spec syntax parses")
                .into_editable();
            let expected = SourceParseAttempt::parse(parser, &target)
                .admit()
                .expect("legal control parses");
            let stats = rewrite_whole_utterance_language_switches(&mut actual)
                .expect("admitted declaration");
            assert_eq!(stats.rewritten_utterances, 1);
            assert_eq!(stats.appended_language_codes, 0);
            let wire = actual.unvalidated_text().into_unvalidated_string();
            assert_eq!(wire, expected.unvalidated_text().into_unvalidated_string());
            let reparsed = SourceParseAttempt::parse(parser, &wire)
                .admit()
                .expect("rewritten wire parses");
            assert!(reparsed.semantic_eq(&expected));
            let errors = talkbank_model::ErrorCollector::new();
            let checked = reparsed
                .align()
                .validated(
                    talkbank_model::RuleSelection::new(),
                    &errors,
                    talkbank_model::model::TranscriptName::Anonymous,
                )
                .expect("rewritten spec control is admitted");
            let mut roundtripped = checked.into_editable();
            let repeated = rewrite_whole_utterance_language_switches(&mut roundtripped)
                .expect("admitted declaration after reparsing");
            assert!(
                repeated.is_empty(),
                "reparsed rewrite must be a fixed point"
            );
            assert_eq!(
                roundtripped.unvalidated_text().into_unvalidated_string(),
                wire
            );
        }
    }

    check(&TreeSitterParser::new().expect("Tree-sitter"));
    check(&talkbank_parser_re2c::Re2cParser::new());
}

/// Guards: mixed explicit language inputs retain word-level attribution.
/// Kind: policy
/// Not a type: Consuming validation retains the actual source and completed findings before edit
///   admission. Several explicit code values can coexist in one utterance. The exact mixed source
///   words must prevent promotion, and an independent snapshot observes the rewrite's real mutation.
///   Refusal must preserve the validation-produced alignment metadata alongside unchanged bytes.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn mixed_explicit_language_specs_preserve_word_level_attribution() {
    let parser = TreeSitterParser::new().expect("parser");
    for fixture in [
        "rules/E255/explicit-markers-resolve-to-different-languages.cha",
        "rules/E255/reversing-mixed-explicit-languages-still-forbids-a-whole-utt.cha",
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(fixture);
        let errors = talkbank_model::ErrorCollector::new();
        let mut file = strict_parse(parser.parse_chat_file(&source))
            .expect("spec syntax parses")
            .align()
            .validated(
                talkbank_model::RuleSelection::new(),
                &errors,
                talkbank_model::model::TranscriptName::Anonymous,
            )
            .expect("mixed explicit languages are valid")
            .into_editable();
        let original = file.clone();
        assert_eq!(file.utterances().count(), 1);
        for utterance in file.utterances() {
            assert!(
                utterance
                    .main
                    .whole_utterance_language_switch_target(file.language_declaration())
                    .is_none(),
                "different resolved languages cannot issue one rewrite capability: {fixture}"
            );
        }
        assert!(
            rewrite_whole_utterance_language_switches(&mut file)
                .expect("admitted declaration")
                .is_empty()
        );
        assert!(original.semantic_eq(&file));
        for (before, after) in original.utterances().zip(file.utterances()) {
            assert!(
                before.alignments().is_some(),
                "validation computed metadata"
            );
            assert!(
                after.alignments().is_some(),
                "refusal preserves metadata: {fixture}"
            );
        }
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "preserve every marker: {fixture}"
        );
    }
}

/// Guards: governing span notation refuses the unspanned language rewrite.
/// Kind: policy
/// Not a type: The concrete source contains a governing span whose language meaning cannot be represented by this unspanned rewrite's admitted operation.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn governing_span_spec_cannot_enter_unspanned_rewrite() {
    let source =
        std::fs::read_to_string(workspace_root().join(
            "spec/rules/E255/a-governing-span-forbids-clearing-the-words-own-language-mar.cha",
        ))
        .expect("canonical governing-span control");
    let parser = TreeSitterParser::new().expect("parser");
    let mut file = strict_parse(parser.parse_chat_file(&source))
        .expect("spec parses")
        .into_editable();
    let original = file.clone();
    for utterance in file.utterances() {
        assert!(
            utterance
                .main
                .whole_utterance_language_switch_target(file.language_declaration())
                .is_none(),
            "span-governed words cannot produce an unspanned capability"
        );
    }
    assert!(
        rewrite_whole_utterance_language_switches(&mut file)
            .expect("admitted declaration")
            .is_empty()
    );
    assert!(original.semantic_eq(&file));
    assert_eq!(
        original.unvalidated_text().into_unvalidated_string(),
        file.unvalidated_text().into_unvalidated_string()
    );
}

/// Guards: language rewriting refuses or preserves an unavailable declaration without fabrication.
/// Kind: policy
/// Not a type: A supplied transcript can lack an admitted declaration, and the rewrite must evaluate that header state without manufacturing a default language list.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn missing_language_header_spec_is_not_fabricated_by_switch_rewrite() {
    let parser = TreeSitterParser::new().expect("parser");
    for fixture in [
        "spec/rules/E504/mixed-language-with-declarations.cha",
        "spec/rules/E504/no-languages-header-with-language-marker.cha",
    ] {
        let input = std::fs::read_to_string(workspace_root().join(fixture))
            .expect("canonical header control/mutation");
        let mut file = strict_parse(parser.parse_chat_file(&input))
            .expect("spec syntax parses")
            .into_editable();
        let original = file.clone();
        match original.language_declaration() {
            Ok(_) => assert!(
                rewrite_whole_utterance_language_switches(&mut file)
                    .expect("admitted declaration")
                    .is_empty()
            ),
            Err(reason) => assert_eq!(
                rewrite_whole_utterance_language_switches(&mut file),
                Err(reason)
            ),
        }
        assert!(
            original.semantic_eq(&file),
            "header handling preserves input: {fixture}"
        );
        assert_eq!(
            original.unvalidated_text().into_unvalidated_string(),
            file.unvalidated_text().into_unvalidated_string()
        );
    }
}
