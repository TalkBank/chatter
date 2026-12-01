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

//! Utterance language metadata and alignment metadata, over parsed utterances.
//!
//! # What this replaces
//!
//! `talkbank-model`'s `model/file/utterance/metadata/tests.rs` built each
//! `Utterance` by hand and wrote the CHAT it meant in a comment beside it:
//! `// *CHI:\tni3 hello@s .` above `Word::new_unchecked("hello@s", "hello")`
//! with `lang = Some(WordLanguageMarker::Shortcut)`. The comment and the
//! struct were two statements of one fact with nothing holding them together.
//! Here the comment IS the input.
//!
//! # Why it moved crates, stated accurately
//!
//! A `#[cfg(test)] mod` in `src/` cannot parse (second instantiation of the
//! crate); an integration test under `tests/` with a dev-dependency cycle
//! could, as `talkbank-derive` does. This crate already depends on the
//! tree-sitter parser and is the cheaper home.
//!
//! # What each test asserts
//!
//! The same things the originals did: the resolved utterance language and its
//! validation tag, the per-word language AND its provenance (`LanguageSource`),
//! the count of word records, code-switch detection, and per-language counts.
//! The provenance is not decoration: a consumer must be able to tell a
//! span-governed word from one the transcriber marked, which is the distinction
//! `SpanShortcut` exists to preserve.

use talkbank_model::ErrorCode;
use talkbank_model::model::{
    DependentTier, LanguageCode, LanguageMetadata, LanguageSource, Utterance, UtteranceLanguage,
    ValidationTag, ValidationTagged, WordLanguages,
};
use talkbank_parser_tests::from_source::{Media, SingleSpeaker};
use talkbank_parser_tests::test_error::TestError;

fn lc(code: &str) -> LanguageCode {
    LanguageCode::new(code).expect("test fixture codes are non-empty")
}

fn codes(list: &[&str]) -> Vec<LanguageCode> {
    list.iter().map(|c| lc(c)).collect()
}

/// Parse one utterance (plus any dependent tiers) into an `Utterance`, after
/// the whole fixture has been checked to be VALID CHAT: every fixture here is
/// meant to be, and the review of the first draft found two that were not
/// (`@ID` naming a language `@Languages` did not declare; bullets with no
/// `@Media`), accepted by a helper that refused only parse faults.
fn utterance(languages: &str, body: &str) -> Result<Utterance, TestError> {
    utterance_with(languages, Media::Undeclared, body)
}

fn utterance_with(languages: &str, media: Media, body: &str) -> Result<Utterance, TestError> {
    SingleSpeaker {
        languages,
        options: None,
        media,
        lines: body,
    }
    .utterance(&[])
}

/// Detached completed values from the immutable production observation.
/// There is one owner for the utterance-wide decision and per-word evidence.
struct LanguageObservation {
    language: UtteranceLanguage,
    metadata: LanguageMetadata,
}

fn computed(utt: Utterance, declared: &[&str]) -> LanguageObservation {
    let declared = codes(declared);
    let (language, metadata) = utt
        .resolve_languages(talkbank_model::DeclaredLanguagesRef::new(&declared))
        .into_parts();
    LanguageObservation { language, metadata }
}

fn word_languages(metadata: &LanguageMetadata) -> Vec<(WordLanguages, LanguageSource)> {
    metadata
        .word_languages
        .iter()
        .map(|word| (word.languages.clone(), word.source.clone()))
        .collect()
}

fn single(code: &str, source: LanguageSource) -> (WordLanguages, LanguageSource) {
    (WordLanguages::Single(lc(code)), source)
}

// ── completed language analysis ───────────────────────────────────────────

/// Default-language resolution populates the utterance and every word.
/// Guards: A declared default language governs each unmarked word.
/// Kind: policy
/// Not a type: Completed immutable resolution excludes pending and separately writable caches.
///   The residual source contract remains. LanguageObservation consumes the producing utterance and moves its completed
///   LanguageMetadata together with its utterance-wide resolution, eliminating ten deep metadata
///   clones and repeated Computed rechecks. Parsed raw utterances and explicit language contexts
///   still require semantic resolution. Alignment controls retain their actual completed sidecars
///   and deliberately invalidate health before recomputation. The supplied zho/eng ni3-hao3 source
///   must resolve both words to zho with Default provenance and report no code switch.
/// State: none
/// Concurrency: none
#[test]
fn default_language_resolves_every_word() -> Result<(), TestError> {
    let LanguageObservation { language, metadata } =
        computed(utterance("zho, eng", "*CHI:\tni3 hao3 .")?, &["zho", "eng"]);
    assert_eq!(
        language,
        UtteranceLanguage::ResolvedDefault { code: lc("zho") }
    );
    assert_eq!(language.validation_tag(), ValidationTag::Clean);
    let computed = &metadata;
    assert_eq!(computed.tier_language, Some(lc("zho")));
    assert_eq!(
        word_languages(&metadata),
        vec![
            single("zho", LanguageSource::Default),
            single("zho", LanguageSource::Default)
        ]
    );
    assert!(!computed.is_code_switching());
    Ok(())
}

/// A word-level `@s` shortcut is a code switch, with its provenance.
/// Guards: A word shortcut selects the alternate declared language with its own provenance.
/// Kind: policy
/// Not a type: Completed immutable resolution excludes pending and separately writable caches.
///   The residual source contract remains. LanguageObservation consumes the producing utterance and moves its completed
///   LanguageMetadata together with its utterance-wide resolution, eliminating ten deep metadata
///   clones and repeated Computed rechecks. Parsed raw utterances and explicit language contexts
///   still require semantic resolution. Alignment controls retain their actual completed sidecars
///   and deliberately invalidate health before recomputation. The supplied ni3/hello@s pair must
///   retain zho Default and eng WordShortcut, one count each and code-switch detection.
/// State: none
/// Concurrency: none
#[test]
fn a_word_shortcut_is_a_code_switch() -> Result<(), TestError> {
    let LanguageObservation { language, metadata } = computed(
        utterance("zho, eng", "*CHI:\tni3 hello@s .")?,
        &["zho", "eng"],
    );
    assert_eq!(
        language,
        UtteranceLanguage::ResolvedDefault { code: lc("zho") }
    );
    assert_eq!(
        word_languages(&metadata),
        vec![
            single("zho", LanguageSource::Default),
            single("eng", LanguageSource::WordShortcut)
        ]
    );
    let computed = &metadata;
    assert!(computed.is_code_switching());
    let counts = computed.count_by_language();
    assert_eq!(counts.get(&lc("zho")), Some(&1));
    assert_eq!(counts.get(&lc("eng")), Some(&1));
    Ok(())
}

/// A `[- code]` precode governs the whole tier.
/// Guards: A tier precode governs unmarked words and the utterance-wide language.
/// Kind: policy
/// Not a type: Completed immutable resolution excludes pending and separately writable caches.
///   The residual source contract remains. LanguageObservation consumes the producing utterance and moves its completed
///   LanguageMetadata together with its utterance-wide resolution, eliminating ten deep metadata
///   clones and repeated Computed rechecks. Parsed raw utterances and explicit language contexts
///   still require semantic resolution. Alignment controls retain their actual completed sidecars
///   and deliberately invalidate health before recomputation. The supplied eng precode under
///   zho/eng declarations must resolve both words to eng TierScoped and retain the scoped utterance
///   state.
/// State: none
/// Concurrency: none
#[test]
fn a_precode_scopes_the_tier() -> Result<(), TestError> {
    let LanguageObservation { language, metadata } = computed(
        // The words must be legal in the PRECODE language: `ni3 hao3` under
        // `[- eng]` is E220 (digits), which the first draft did not notice.
        utterance("zho, eng", "*CHI:\t[- eng] hello world .")?,
        &["zho", "eng"],
    );
    assert_eq!(
        language,
        UtteranceLanguage::ResolvedTierScoped { code: lc("eng") }
    );
    assert_eq!(metadata.tier_language, Some(lc("eng")));
    assert_eq!(
        word_languages(&metadata),
        vec![
            single("eng", LanguageSource::TierScoped),
            single("eng", LanguageSource::TierScoped)
        ]
    );
    Ok(())
}

/// Words inside a group contribute to the same flat sequence, in order.
///
/// The original assembled a bare `Group`; a bare `<...>` with no annotation is
/// not a parse shape, so this uses a group carrying a scoped stressing
/// annotation, which the walker descends into the same way.
/// Guards: Grouped speech retains ordered per-word language observations.
/// Kind: policy
/// Not a type: Completed immutable resolution excludes pending and separately writable caches.
///   The residual source contract remains. LanguageObservation consumes the producing utterance and moves its completed
///   LanguageMetadata together with its utterance-wide resolution, eliminating ten deep metadata
///   clones and repeated Computed rechecks. Parsed raw utterances and explicit language contexts
///   still require semantic resolution. Alignment controls retain their actual completed sidecars
///   and deliberately invalidate health before recomputation. The supplied grouped ni3/hello@s
///   followed by hao3 must resolve Default/WordShortcut/Default in source order and detect code
///   switching.
/// State: none
/// Concurrency: none
#[test]
fn words_inside_a_group_are_recorded_in_order() -> Result<(), TestError> {
    let LanguageObservation { metadata, .. } = computed(
        utterance("zho, eng", "*CHI:\t<ni3 hello@s> [!] hao3 .")?,
        &["zho", "eng"],
    );
    assert_eq!(
        word_languages(&metadata),
        vec![
            single("zho", LanguageSource::Default),
            single("eng", LanguageSource::WordShortcut),
            single("zho", LanguageSource::Default),
        ]
    );
    assert!(metadata.is_code_switching());
    Ok(())
}

/// A word inside a QUOTATION is a word and gets a record, in order.
///
/// The walk once recursed into groups only, so words inside a quotation got
/// no record AND did not advance the shared counter, and every word after a
/// quotation carried another word's index. The count and the order are the
/// two halves of that regression.
/// Guards: Quoted speech contributes its own ordered language record.
/// Kind: policy
/// Not a type: Completed immutable resolution excludes pending and separately writable caches.
///   The residual source contract remains. LanguageObservation consumes the producing utterance and moves its completed
///   LanguageMetadata together with its utterance-wide resolution, eliminating ten deep metadata
///   clones and repeated Computed rechecks. Parsed raw utterances and explicit language contexts
///   still require semantic resolution. Alignment controls retain their actual completed sidecars
///   and deliberately invalidate health before recomputation. The supplied hao3 quoted-ni3 ma
///   source must produce exactly three Default provenance records.
/// State: none
/// Concurrency: none
#[test]
fn words_inside_a_quotation_are_recorded_in_order() -> Result<(), TestError> {
    let LanguageObservation { metadata, .. } = computed(
        utterance("zho", "*CHI:\thao3 \u{201c}ni3\u{201d} ma .")?,
        &["zho"],
    );
    let sources: Vec<LanguageSource> = word_languages(&metadata)
        .into_iter()
        .map(|(_, s)| s)
        .collect();
    assert_eq!(
        sources,
        vec![LanguageSource::Default; 3],
        "the quoted word must get a record too"
    );
    Ok(())
}

/// With no tier language and no default, everything is unresolved, and the
/// utterance language carries an error tag.
/// Guards: Absent language context produces explicit unresolved evidence.
/// Kind: policy
/// Not a type: Completed immutable resolution excludes pending and separately writable caches.
///   The residual source contract remains. LanguageObservation consumes the producing utterance and moves its completed
///   LanguageMetadata together with its utterance-wide resolution, eliminating ten deep metadata
///   clones and repeated Computed rechecks. Parsed raw utterances and explicit language contexts
///   still require semantic resolution. Alignment controls retain their actual completed sidecars
///   and deliberately invalidate health before recomputation. The supplied hello utterance
///   recomputed with no declarations must retain Unresolved utterance/word state Error tag and
///   absent tier language.
/// State: none
/// Concurrency: none
#[test]
fn nothing_declared_leaves_everything_unresolved() -> Result<(), TestError> {
    // The FILE declares a language so it parses; the method is handed none,
    // which is the question the original asked.
    let LanguageObservation { language, metadata } =
        computed(utterance("eng", "*CHI:\thello .")?, &[]);
    assert_eq!(language, UtteranceLanguage::Unresolved);
    assert_eq!(language.validation_tag(), ValidationTag::Error);
    assert_eq!(metadata.tier_language, None);
    assert_eq!(
        word_languages(&metadata),
        vec![(WordLanguages::Unresolved, LanguageSource::Unresolved)]
    );
    Ok(())
}

// ── code-switch spans ───────────────────────────────────────────────────

/// Words inside `<...> [@s]` resolve to the span's language, and say the
/// SPAN was the reason.
/// Guards: A shortcut annotation governs every word inside its span.
/// Kind: policy
/// Not a type: Completed immutable resolution excludes pending and separately writable caches.
///   The residual source contract remains. LanguageObservation consumes the producing utterance and moves its completed
///   LanguageMetadata together with its utterance-wide resolution, eliminating ten deep metadata
///   clones and repeated Computed rechecks. Parsed raw utterances and explicit language contexts
///   still require semantic resolution. Alignment controls retain their actual completed sidecars
///   and deliberately invalidate health before recomputation. The supplied nld ik plus annotated
///   how-to span must retain nld Default and two eng SpanShortcut observations.
/// State: none
/// Concurrency: none
#[test]
fn span_words_resolve_to_the_span_language() -> Result<(), TestError> {
    let LanguageObservation { metadata, .. } = computed(
        utterance("nld, eng", "*CHI:\tik <how to> [@s] .")?,
        &["nld", "eng"],
    );
    assert_eq!(
        word_languages(&metadata),
        vec![
            single("nld", LanguageSource::Default),
            single("eng", LanguageSource::SpanShortcut),
            single("eng", LanguageSource::SpanShortcut),
        ]
    );
    Ok(())
}

/// An explicit `<...> [@s:code]` names the language directly, and says so.
/// Guards: An explicit span marker retains its named language.
/// Kind: policy
/// Not a type: Completed immutable resolution excludes pending and separately writable caches.
///   The residual source contract remains. LanguageObservation consumes the producing utterance and moves its completed
///   LanguageMetadata together with its utterance-wide resolution, eliminating ten deep metadata
///   clones and repeated Computed rechecks. Parsed raw utterances and explicit language contexts
///   still require semantic resolution. Alignment controls retain their actual completed sidecars
///   and deliberately invalidate health before recomputation. The supplied hola span marked spa
///   must produce exactly one spa SpanExplicit observation.
/// State: none
/// Concurrency: none
#[test]
fn explicit_span_words_resolve_to_the_named_language() -> Result<(), TestError> {
    let LanguageObservation { metadata, .. } =
        computed(utterance("eng", "*CHI:\t<hola> [@s:spa] .")?, &["eng"]);
    assert_eq!(
        word_languages(&metadata),
        vec![single("spa", LanguageSource::SpanExplicit)]
    );
    Ok(())
}

/// A word's OWN marker wins over an enclosing span, and the provenance follows
/// the marker.
/// Guards: An explicit word marker takes precedence over its enclosing span marker.
/// Kind: policy
/// Not a type: Completed immutable resolution excludes pending and separately writable caches.
///   The residual source contract remains. LanguageObservation consumes the producing utterance and moves its completed
///   LanguageMetadata together with its utterance-wide resolution, eliminating ten deep metadata
///   clones and repeated Computed rechecks. Parsed raw utterances and explicit language contexts
///   still require semantic resolution. Alignment controls retain their actual completed sidecars
///   and deliberately invalidate health before recomputation. The supplied ciao@s:ita inside a spa
///   span must retain ita WordExplicit.
/// State: none
/// Concurrency: none
#[test]
fn a_words_own_marker_wins_over_an_enclosing_span() -> Result<(), TestError> {
    let LanguageObservation { metadata, .. } = computed(
        utterance("eng", "*CHI:\t<ciao@s:ita> [@s:spa] .")?,
        &["eng"],
    );
    assert_eq!(
        word_languages(&metadata),
        vec![single("ita", LanguageSource::WordExplicit)]
    );
    Ok(())
}

/// Guards: A single-word scope owns its word. A word shortcut in an explicit
///   span uses the utterance precode and keeps its own provenance.
/// Kind: policy
/// Not a type: The admitted source fixes the transcript and the governing
///   marker. The declared languages and nested CHAT scopes decide the resulting
///   code and provenance for each actual word.
/// State: two immutable authored transcripts, with a separately admitted model per parser.
/// Concurrency: no shared mutable state.
#[test]
fn authored_code_switch_scopes_preserve_resolved_language_and_provenance() {
    use talkbank_model::{ChatParser, ErrorCollector, SourceParseAttempt};
    use talkbank_parser_tests::repo_paths::spec_example;

    fn check(parser: &impl ChatParser, source: &str, expected: &[(WordLanguages, LanguageSource)]) {
        let parsed = SourceParseAttempt::parse(parser, source)
            .admit()
            .expect("authored example parses");
        let errors = ErrorCollector::new();
        let validated = parsed
            .align()
            .validated(
                talkbank_model::RuleSelection::new(),
                &errors,
                talkbank_model::model::TranscriptName::Anonymous,
            )
            .expect("authored example validates");
        let file = validated.document();
        let analysis = file.analyze_languages();
        let metadata = analysis
            .utterances()
            .next()
            .expect("one utterance")
            .metadata();
        assert_eq!(word_languages(metadata), expected);
    }

    let tree = talkbank_parser::TreeSitterParser::new().expect("parser");
    let native = talkbank_parser_re2c::Re2cParser::new();
    for (example, expected) in [
        (
            "notation/code-switching/single-item-scope.cha",
            vec![
                single("eng", LanguageSource::Default),
                single("fra", LanguageSource::SpanExplicit),
                single("spa", LanguageSource::SpanShortcut),
            ],
        ),
        (
            "notation/code-switching/word-shortcut-inside-explicit-span.cha",
            vec![
                single("spa", LanguageSource::TierScoped),
                single("eng", LanguageSource::WordShortcut),
                single("fra", LanguageSource::SpanExplicit),
                single("spa", LanguageSource::TierScoped),
            ],
        ),
    ] {
        let source = spec_example(example);
        check(&tree, &source, &expected);
        check(&native, &source, &expected);
    }
}

// ── alignment metadata ──────────────────────────────────────────────────

const ALIGNED: &str =
    "*CHI:\thello .\n%mor:\tnoun|hello .\n%gra:\t1|0|ROOT 2|1|PUNCT\n%pho:\thelo\n%wor:\thello .";

/// A `%gra` taint suppresses only the `%mor<->%gra` alignment, as a warning.
/// Guards: Grammar recovery invalidates only the alignment that depends on grammar.
/// Kind: policy
/// Not a type: Completed immutable resolution excludes pending and separately writable caches.
///   The residual source contract remains. LanguageObservation consumes the producing utterance and moves its completed
///   LanguageMetadata together with its utterance-wide resolution, eliminating ten deep metadata
///   clones and repeated Computed rechecks. Parsed raw utterances and explicit language contexts
///   still require semantic resolution. Alignment controls retain their actual completed sidecars
///   and deliberately invalidate health before recomputation. The actual parsed fixture after
///   explicit Gra taint must retain MOR/PHO/WOR sidecars and issue the exact warning explaining GRA
///   suppression.
/// State: none
/// Concurrency: none
#[test]
fn a_gra_taint_suppresses_only_the_gra_alignment() -> Result<(), TestError> {
    let mut utt = utterance("eng", ALIGNED)?;
    utt.record_dependent_recovery(
        talkbank_parser_tests::test_error::simulated_recovery(),
        |entry| matches!(entry.tier, DependentTier::Gra(_)),
    );
    utt.compute_alignments();
    let alignments = utt.alignments().expect("computed alignments");
    assert!(alignments.mor.as_ref().expect("mor").is_error_free());
    assert!(alignments.pho.as_ref().expect("pho").is_error_free());
    assert!(matches!(
        alignments.wor_timings,
        Some(talkbank_model::alignment::WorTimingSidecar::Positional { .. })
    ));
    let gra = alignments.gra.as_ref().expect("gra");
    assert_eq!(gra.errors().len(), 1);
    assert_eq!(gra.errors()[0].code, ErrorCode::AlignmentNotChecked);
    assert!(
        gra.errors()[0].message.contains(
            "Tier validation warning: skipped %mor\u{2194}%gra alignment because %gra tier \
             had parse errors during recovery"
        ),
        "{}",
        gra.errors()[0].message
    );
    Ok(())
}

/// A main-tier taint suppresses the main-dependent alignments and keeps
/// `%mor<->%gra`, which does not read the main tier.
/// Guards: Main-tier recovery invalidates main-dependent alignments while preserving MOR/GRA.
/// Kind: policy
/// Not a type: Completed immutable resolution excludes pending and separately writable caches.
///   The residual source contract remains. LanguageObservation consumes the producing utterance and moves its completed
///   LanguageMetadata together with its utterance-wide resolution, eliminating ten deep metadata
///   clones and repeated Computed rechecks. Parsed raw utterances and explicit language contexts
///   still require semantic resolution. Alignment controls retain their actual completed sidecars
///   and deliberately invalidate health before recomputation. The parsed fixture after explicit
///   Main taint must issue exact MOR/PHO warnings remove WOR timing and retain error-free GRA
///   alignment.
/// State: none
/// Concurrency: none
#[test]
fn a_main_taint_keeps_the_mor_gra_alignment() -> Result<(), TestError> {
    let mut utt = utterance("eng", ALIGNED)?;
    utt.record_main_recovery(talkbank_parser_tests::test_error::simulated_recovery());
    utt.compute_alignments();
    let alignments = utt.alignments().expect("computed alignments");
    for (name, errors) in [
        ("mor", alignments.mor.as_ref().expect("mor").errors()),
        ("pho", alignments.pho.as_ref().expect("pho").errors()),
    ] {
        assert_eq!(errors.len(), 1, "{name}");
        assert_eq!(errors[0].code, ErrorCode::AlignmentNotChecked, "{name}");
        let skipped = format!(
            "Tier validation warning: skipped main\u{2194}%{name} alignment because main tier \
             had parse errors during recovery"
        );
        assert!(
            errors[0].message.contains(&skipped),
            "{}",
            errors[0].message
        );
    }
    assert!(alignments.wor_timings.is_none());
    assert!(alignments.gra.as_ref().expect("gra").is_error_free());
    Ok(())
}

/// `%wor` alignment is positional over matching counts and keeps the inline
/// bullets on the `%wor` words.
/// Guards: WOR positional correspondence preserves actual optional timing payloads.
/// Kind: policy
/// Not a type: Completed immutable resolution excludes pending and separately writable caches.
///   The residual source contract remains. LanguageObservation consumes the producing utterance and moves its completed
///   LanguageMetadata together with its utterance-wide resolution, eliminating ten deep metadata
///   clones and repeated Computed rechecks. Parsed raw utterances and explicit language contexts
///   still require semantic resolution. Alignment controls retain their actual completed sidecars
///   and deliberately invalidate health before recomputation. The supplied one-two source with one
///   timed WOR word must retain positional count two and exact Some(100,220)/None bullets.
/// State: none
/// Concurrency: none
#[test]
fn wor_alignment_is_positional_and_keeps_inline_bullets() -> Result<(), TestError> {
    let mut utt = utterance_with(
        "eng",
        Media::Declared,
        "*CHI:\tone two .\n%wor:\tone \u{15}100_220\u{15} two .",
    )?;
    utt.compute_alignments();
    let alignments = utt.alignments().expect("computed alignments");
    assert_eq!(
        alignments.wor_timings,
        Some(talkbank_model::alignment::WorTimingSidecar::Positional { count: 2 })
    );
    let bullets: Vec<Option<(u64, u64)>> = utt
        .dependent_tiers
        .iter()
        .filter_map(|dt| {
            let DependentTier::Wor(wor) = &dt.tier else {
                return None;
            };
            Some(wor.words())
        })
        .flatten()
        .map(|w| {
            w.inline_bullet
                .as_ref()
                .map(|b| (b.timing.start_ms, b.timing.end_ms))
        })
        .collect();
    assert_eq!(bullets, vec![Some((100, 220)), None]);
    Ok(())
}

/// Guards: In the same utterance, a pause adds a PHO/MOD position but
///   neither a MOR nor a SIN position, and a MOR clitic adds a GRA chunk.
///   A later utterance contributes a zero action to SIN without IPA tiers.
/// Kind: contract
/// Not a type: Counted source owners keep the parsed tiers with their counts.
///   They cannot determine which domains the authored pause, clitic and zero
///   contribute to or the resulting public alignment cardinalities.
/// State: [committed-source-bytes] One authored CHAT example supplies all tiers.
/// Concurrency: Both parsers own their admitted models for this invocation.
#[test]
fn mixed_tier_positions_survive_completed_alignment() -> Result<(), TestError> {
    use talkbank_parser_tests::repo_paths::spec_example;

    fn observe(parser: &impl talkbank_model::ChatParser, source: &str) -> Result<(), TestError> {
        let admitted = talkbank_model::SourceParseAttempt::parse(parser, source)
            .admit()
            .expect("authored source parses");
        let valid = admitted
            .align()
            .validated(
                talkbank_model::RuleSelection::new(),
                &talkbank_model::NullErrorSink,
                talkbank_model::model::TranscriptName::Anonymous,
            )
            .expect("authored source validates");
        let mut utterances = valid.document().utterances();
        let mixed = utterances
            .next()
            .and_then(Utterance::alignments)
            .expect("completed mixed tier alignment");
        let action = utterances
            .next()
            .and_then(Utterance::alignments)
            .expect("completed action alignment");
        assert_eq!(
            (
                mixed.units.main_mor.len(),
                mixed.units.main_pho.len(),
                mixed.units.main_sin.len(),
                mixed.units.mor_chunks.len(),
            ),
            (3, 4, 3, 5)
        );
        assert_eq!(
            (
                mixed.mor.as_ref().map(|tier| tier.pairs().len()),
                mixed.gra.as_ref().map(|tier| tier.pairs().len()),
                mixed.mod_.as_ref().map(|tier| tier.pairs().len()),
                mixed.pho.as_ref().map(|tier| tier.pairs().len()),
                mixed.sin.as_ref().map(|tier| tier.pairs().len()),
            ),
            (Some(3), Some(5), Some(4), Some(4), Some(3))
        );
        assert_eq!(
            (
                action.units.main_mor.len(),
                action.units.main_pho.len(),
                action.units.main_sin.len(),
                action.sin.as_ref().map(|tier| tier.pairs().len()),
            ),
            (1, 1, 2, Some(2))
        );
        Ok(())
    }

    let source = spec_example(
        "notation/dependent-tiers/one-utterance-with-distinct-alignment-populations.cha",
    );
    observe(&talkbank_parser::TreeSitterParser::new()?, &source)?;
    observe(&talkbank_parser_re2c::Re2cParser::new(), &source)
}
