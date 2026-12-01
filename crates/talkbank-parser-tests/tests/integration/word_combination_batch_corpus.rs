//! Canonical word combinations travel admitted source, typed content and policy.
use super::*;
use talkbank_model::alignment::helpers::{TierDomain, TierWord, WordItem, walk_words};
use talkbank_model::model::ShorteningItem;
use talkbank_model::model::content::word::WordLeaf;
use talkbank_model::model::{
    CADelimiterType, FormType, SemanticEq, TranscriptName, Word, WordCategory, WordContent,
    WordLanguageMarker, WordStressMarkerType,
};
use talkbank_model::{ErrorCode, ErrorCollector};

/// Only an error-free parsed and validated file supplies control spans.
struct AdmittedFile<'source> {
    source: &'source str,
    file: talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile>,
}
impl<'source> AdmittedFile<'source> {
    fn parse(source: &'source str) -> Self {
        let parser = TreeSitterParser::new().expect("parser");
        let file = strict_parse(parser.parse_chat_file(source)).expect("clean control parse");
        let file = file
            .align()
            .validated(
                talkbank_model::RuleSelection::new(),
                &talkbank_model::NullErrorSink,
                TranscriptName::Anonymous,
            )
            .expect("validated control source");
        assert!(
            talkbank_parser_tests::from_source::beyond_overlap_pairing_warnings(
                file.validation().diagnostics()
            )
            .is_empty(),
            "control warnings: {:?}",
            file.validation().diagnostics()
        );
        Self { source, file }
    }
    fn words(&self) -> Vec<(&Word, Wrapper)> {
        let mut words = Vec::new();
        for utterance in self.file.utterances() {
            walk_words(
                &utterance.main.content.content,
                None,
                &mut |item| match item {
                    WordItem::Word(word) => words.push((word, Wrapper::Plain)),
                    WordItem::ReplacedWord(word) => words.push((&word.word, Wrapper::Replaced)),
                    WordItem::Separator(_) => panic!("authored control has no separators"),
                },
            );
        }
        words
    }
    fn word(&self, spelling: &str) -> &Word {
        let words: Vec<_> = self
            .words()
            .into_iter()
            .filter(|(word, _)| {
                self.source.get(
                    word.location.span().expect("located").start()
                        ..word.location.span().expect("located").end(),
                ) == Some(spelling)
            })
            .collect();
        assert_eq!(words.len(), 1, "unique authored target: {spelling}");
        words[0].0
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Wrapper {
    Plain,
    Replaced,
}
#[derive(Debug, PartialEq, Eq)]
enum Element<'text> {
    Text(&'text str),
    Phonetic(&'text str),
    Shortening(&'text str),
    Lengthening(usize),
    Clitic,
    Compound,
    Linkage,
    Pause,
    Stress(WordStressMarkerType),
    Overlap,
    Delimiter(CADelimiterType),
}
#[derive(Clone, Copy)]
enum Language {
    None,
    Shortcut,
    Explicit(&'static str),
}
struct ExpectedWord {
    spelling: &'static str,
    content: Vec<Element<'static>>,
    category: Option<WordCategory>,
    form: Option<FormType>,
    language: Language,
    pos: Option<&'static str>,
    wrapper: Wrapper,
}
impl ExpectedWord {
    fn new(spelling: &'static str, content: Vec<Element<'static>>) -> Self {
        Self {
            spelling,
            content,
            category: None,
            form: None,
            language: Language::None,
            pos: None,
            wrapper: Wrapper::Plain,
        }
    }
    fn category(mut self, category: WordCategory) -> Self {
        self.category = Some(category);
        self
    }
    fn form(mut self, form: FormType) -> Self {
        self.form = Some(form);
        self
    }
    fn language(mut self, language: Language) -> Self {
        self.language = language;
        self
    }
    fn pos(mut self, pos: &'static str) -> Self {
        self.pos = Some(pos);
        self
    }
    fn replaced(mut self) -> Self {
        self.wrapper = Wrapper::Replaced;
        self
    }
}

fn assert_reference(name: &str, expected: Vec<ExpectedWord>) {
    let source = std::fs::read_to_string(
        workspace_root().join(format!("corpus/reference/word-features/{name}.cha")),
    )
    .expect("authored reference");
    let admitted = AdmittedFile::parse(&source);
    let words = admitted.words();
    assert_eq!(words.len(), expected.len());
    for ((word, wrapper), expected) in words.into_iter().zip(expected) {
        // A shortening is its omitted text, item by item; its parentheses add
        // nothing.
        let actual: Vec<_> = word
            .lexical_parts()
            .filter_map(|part| {
                Some(match part.leaf() {
                    WordLeaf::ShorteningItem(ShorteningItem::Text(text)) => {
                        Element::Shortening(text.as_ref())
                    }
                    WordLeaf::ShorteningItem(ShorteningItem::Linkage(_)) => Element::Linkage,
                    WordLeaf::ShorteningOpen(_) | WordLeaf::ShorteningClose(_) => return None,
                    WordLeaf::Item(item) => match item {
                        WordContent::Text(text) => Element::Text(text.as_ref()),
                        WordContent::Phonetic(text) => Element::Phonetic(text.as_ref()),
                        WordContent::Lengthening(value) => Element::Lengthening(value.count.get()),
                        WordContent::CliticBoundary(_) => Element::Clitic,
                        WordContent::CompoundMarker(_) => Element::Compound,
                        WordContent::LinkageMarker(_) => Element::Linkage,
                        WordContent::SyllablePause(_) => Element::Pause,
                        WordContent::StressMarker(value) => Element::Stress(value.marker_type),
                        WordContent::OverlapPoint(_) => Element::Overlap,
                        WordContent::CADelimiter(value) => Element::Delimiter(value.delimiter_type),
                        WordContent::Shortening(_)
                        | WordContent::CAElement(_)
                        | WordContent::UnderlineBegin(_)
                        | WordContent::UnderlineEnd(_) => panic!(
                            "unexpected typed content in {}: {item:?}",
                            expected.spelling
                        ),
                    },
                })
            })
            .collect();
        assert_eq!(actual, expected.content, "{}", expected.spelling);
        assert_eq!(
            word.category(),
            expected.category.as_ref(),
            "{}",
            expected.spelling
        );
        assert_eq!(
            word.form_type().cloned(),
            expected.form,
            "{}",
            expected.spelling
        );
        assert_eq!(word.part_of_speech.as_deref(), expected.pos);
        assert_eq!(wrapper, expected.wrapper);
        match (word.language_marker(), expected.language) {
            (None, Language::None) | (Some(WordLanguageMarker::Shortcut), Language::Shortcut) => {}
            (Some(WordLanguageMarker::Explicit(code)), Language::Explicit(expected)) => {
                assert_eq!(code.as_str(), expected)
            }
            _ => panic!(
                "unexpected language marker in {}: {:?}",
                expected.spelling,
                word.language_marker().cloned()
            ),
        }
        assert_eq!(
            source.get(
                word.location.span().expect("located").start()
                    ..word.location.span().expect("located").end()
            ),
            Some(expected.spelling)
        );
        assert_eq!(
            word.to_chat_string(),
            expected.spelling,
            "markers retain their parenthesis side"
        );
        let policy = match expected.category {
            Some(WordCategory::Filler) => [false, true, true, true],
            Some(WordCategory::Nonword | WordCategory::PhonologicalFragment) => {
                [false, false, true, true]
            }
            Some(WordCategory::Omission | WordCategory::CAOmission) => [false; 4],
            None => [true; 4],
        };
        for (domain, counts) in [
            TierDomain::Mor,
            TierDomain::Wor,
            TierDomain::Pho,
            TierDomain::Sin,
        ]
        .into_iter()
        .zip(policy)
        {
            assert_eq!(
                TierWord::admit(word, domain).is_some(),
                counts,
                "{}: {domain:?}",
                expected.spelling
            );
        }
    }
    assert_eq!(admitted.file.to_chat_string(), source);
}

/// Guards: sound-category combinations retain each authored feature and spelling
/// Kind: transcript
/// Not a type: Validated source controls supply actual words, while the parser must still lower the supplied filler and nonword spellings into their exact feature sequences without changing category policy.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn sound_categories_preserve_features_without_changing_tier_policy() {
    use CADelimiterType::Creaky;
    use Element::{Delimiter as D, Lengthening as L, Overlap as O, Pause as P, Text as T};
    use WordCategory::{Filler as F, Nonword as N};
    let w = ExpectedWord::new;
    assert_reference(
        "sound-category-combinations",
        vec![
            w("&-hmm:", vec![T("hmm"), L(1)]).category(F),
            w("&-h:um", vec![T("h"), L(1), T("um")]).category(F),
            w("&-erm@b", vec![T("erm")]).category(F).form(FormType::B),
            w("⌈anchor", vec![O, T("anchor")]),
            w("&-uh⌉", vec![T("uh"), O]).category(F),
            w("&~baba@b", vec![T("baba")]).category(N).form(FormType::B),
            w("&~ba:", vec![T("ba"), L(1)]).category(N),
            w(
                "&~ba:ba:bu:",
                vec![T("ba"), L(1), T("ba"), L(1), T("bu"), L(1)],
            )
            .category(N),
            w("&~ba:ba:bu", vec![T("ba"), L(1), T("ba"), L(1), T("bu")]).category(N),
            w("&~ba:ba:", vec![T("ba"), L(1), T("ba"), L(1)]).category(N),
            w("&~ba^ba", vec![T("ba"), P, T("ba")]).category(N),
            w("&~ba^ba^ba", vec![T("ba"), P, T("ba"), P, T("ba")]).category(N),
            w(
                "&~ba^ba^ba^ba^ba",
                vec![T("ba"), P, T("ba"), P, T("ba"), P, T("ba"), P, T("ba")],
            )
            .category(N),
            w(
                "&~ba⁎ba:⁎",
                vec![T("ba"), D(Creaky), T("ba"), L(1), D(Creaky)],
            )
            .category(N),
        ],
    );
}

/// Guards: CA omission words keep exterior overlap and delimiter markers in order
/// Kind: transcript
/// Not a type: The omission category excludes ordinary lexical interpretation, while the five authored byte combinations still determine whether each exterior marker is lowered outside the parentheses.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn ca_omission_markers_stay_outside_the_lexical_parentheses() {
    use CADelimiterType::Faster;
    use Element::{Delimiter as D, Overlap as O, Text as T};
    let w = ExpectedWord::new;
    assert_reference(
        "ca-omission-combinations",
        vec![
            w("⌈(maybe)", vec![O, T("maybe")]).category(WordCategory::CAOmission),
            w("(soon)⌉", vec![T("soon"), O]).category(WordCategory::CAOmission),
            w("⌈(later)⌉", vec![O, T("later"), O]).category(WordCategory::CAOmission),
            w("∆(near)", vec![D(Faster), T("near")]).category(WordCategory::CAOmission),
            w("(far)∆", vec![T("far"), D(Faster)]).category(WordCategory::CAOmission),
        ],
    );
}

/// Guards: repeated segment boundaries and single-piece and composite phonetic forms preserve the
///   exact authored spelling and metadata.
/// Kind: transcript
/// Not a type: The typed source fixture prevents fabricated control spans, while the long supplied combinations can still lose repeated clitic, compound, pause or suffix leaves during native lowering.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn repeated_segments_suffixes_and_phonetic_folding_preserve_every_leaf() {
    use Element::{
        Clitic as C, Compound as M, Lengthening as L, Overlap as O, Pause as P, Phonetic as U,
        Shortening as H, Stress as S, Text as T,
    };
    use WordStressMarkerType::{Primary, Secondary};
    let w = ExpectedWord::new;
    assert_reference(
        "segment-metadata-combinations",
        vec![
            w("ra~mi~na", vec![T("ra"), C, T("mi"), C, T("na")]),
            w(
                "ra~mi~na~lo",
                vec![T("ra"), C, T("mi"), C, T("na"), C, T("lo")],
            ),
            w(
                "ra~mi~na~lo~su",
                vec![T("ra"), C, T("mi"), C, T("na"), C, T("lo"), C, T("su")],
            ),
            w(
                "ra~mi~na~lo~su~te",
                vec![
                    T("ra"),
                    C,
                    T("mi"),
                    C,
                    T("na"),
                    C,
                    T("lo"),
                    C,
                    T("su"),
                    C,
                    T("te"),
                ],
            ),
            w(
                "ra~mi~na~lo~su~te~vi",
                vec![
                    T("ra"),
                    C,
                    T("mi"),
                    C,
                    T("na"),
                    C,
                    T("lo"),
                    C,
                    T("su"),
                    C,
                    T("te"),
                    C,
                    T("vi"),
                ],
            ),
            w(
                "sun+flower+seed",
                vec![T("sun"), M, T("flower"), M, T("seed")],
            ),
            w(
                "rain+water+storage+tank",
                vec![T("rain"), M, T("water"), M, T("storage"), M, T("tank")],
            ),
            w(
                "blue+green+garden+stone+path",
                vec![
                    T("blue"),
                    M,
                    T("green"),
                    M,
                    T("garden"),
                    M,
                    T("stone"),
                    M,
                    T("path"),
                ],
            ),
            w(
                "red+blue+green+flow(er)+seed+box",
                vec![
                    T("red"),
                    M,
                    T("blue"),
                    M,
                    T("green"),
                    M,
                    T("flow"),
                    H("er"),
                    M,
                    T("seed"),
                    M,
                    T("box"),
                ],
            ),
            w(
                "vo^ca^bu^la",
                vec![T("vo"), P, T("ca"), P, T("bu"), P, T("la")],
            ),
            w("vo^ca^bu", vec![T("vo"), P, T("ca"), P, T("bu")]).replaced(),
            w("vo^ca", vec![T("vo"), P, T("ca")]).replaced(),
            w("chir^rup@o", vec![T("chir"), P, T("rup")]).form(FormType::O),
            w("chir^rup^ing@o", vec![T("chir"), P, T("rup"), P, T("ing")]).form(FormType::O),
            w(
                "chir^rup^ing^ly@o",
                vec![T("chir"), P, T("rup"), P, T("ing"), P, T("ly")],
            )
            .form(FormType::O),
            w("ri::ver", vec![T("ri"), L(2), T("ver")]),
            w("ri:::ver", vec![T("ri"), L(3), T("ver")]),
            w(
                "ri:ver:bank:",
                vec![T("ri"), L(1), T("ver"), L(1), T("bank"), L(1)],
            ),
            w("ri:ver:", vec![T("ri"), L(1), T("ver"), L(1)]),
            w(
                "ri:ver:bank",
                vec![T("ri"), L(1), T("ver"), L(1), T("bank")],
            ),
            w("chir:rup@o", vec![T("chir"), L(1), T("rup")]).form(FormType::O),
            w("chirrup:@o", vec![T("chirrup"), L(1)]).form(FormType::O),
            w(
                "chir:rup:ing@o",
                vec![T("chir"), L(1), T("rup"), L(1), T("ing")],
            )
            .form(FormType::O),
            w("chir:rup:@o", vec![T("chir"), L(1), T("rup"), L(1)]).form(FormType::O),
            w("chi::rp@o", vec![T("chi"), L(2), T("rp")]).form(FormType::O),
            w("chirp::@o", vec![T("chirp"), L(2)]).form(FormType::O),
            w("ˈriver", vec![S(Primary), T("river")]),
            w("ˈriver:", vec![S(Primary), T("river"), L(1)]),
            w("reˈmark", vec![T("re"), S(Primary), T("mark")]).replaced(),
            w("ˈriˌver", vec![S(Primary), T("ri"), S(Secondary), T("ver")]),
            w("⌈ˈriver", vec![O, S(Primary), T("river")]),
            w("boundary⌉", vec![T("boundary"), O]),
            w("⌈(re)mark", vec![O, H("re"), T("mark")]),
            w("boundary⌉", vec![T("boundary"), O]),
            w("⌈(re)ma::rk", vec![O, H("re"), T("ma"), L(2), T("rk")]),
            w("boundary⌉", vec![T("boundary"), O]),
            w("chirrup@o$n", vec![T("chirrup")])
                .form(FormType::O)
                .pos("n"),
            w("café@s:spa$n", vec![T("café")])
                .language(Language::Explicit("spa"))
                .pos("n"),
            w("murmur@s$n", vec![T("murmur")])
                .language(Language::Shortcut)
                .pos("n"),
            w("sol+luna@s:spa$n", vec![T("sol"), M, T("luna")])
                .language(Language::Explicit("spa"))
                .pos("n"),
            w("con~ella@s:spa$pro", vec![T("con"), C, T("ella")])
                .language(Language::Explicit("spa"))
                .pos("pro"),
            w("cari(ño)@s:spa$n", vec![T("cari"), H("ño")])
                .language(Language::Explicit("spa"))
                .pos("n"),
            w("anchor", vec![T("anchor")]),
            w("bo^nito@s:spa", vec![T("bo"), P, T("nito")]).language(Language::Explicit("spa")),
            w("sol+luna@s:spa", vec![T("sol"), M, T("luna")]).language(Language::Explicit("spa")),
            w("anchor", vec![T("anchor")]),
            w("ŋa@u", vec![U("ŋa")]).form(FormType::U),
            w("tʃɛ:@u", vec![U("tʃɛ:")]).form(FormType::U),
            w("ˌtʃ:ɛ~ɪ+mə^n(ə)↑@u$n", vec![U("ˌtʃ:ɛ~ɪ+mə^n(ə)↑")])
                .form(FormType::U)
                .pos("n"),
        ],
    );
}

#[derive(Clone, Copy)]
enum Mutation {
    Append(&'static str),
    Word(&'static str),
}
/// A rule directory's control and mutant, named: `(control, mutant,
/// spelling, mutation)`, each file relative to `spec/rules/{rule}/`.
fn assert_rule_policy_pairs(
    rule: &str,
    diagnostic: ErrorCode,
    pairs: &[(&str, &str, &str, Mutation)],
) {
    let parser = TreeSitterParser::new().expect("parser");
    let read = |name: &str| {
        talkbank_parser_tests::repo_paths::spec_example(&format!("rules/{rule}/{name}"))
    };
    for (control, mutant, spelling, mutation) in pairs {
        check_policy_pair(
            &parser,
            rule,
            &read(control),
            &read(mutant),
            spelling,
            *mutation,
            diagnostic,
        );
    }
}

/// The mutant differs from its clean control only by `mutation` at
/// `spelling`, and reports exactly `diagnostic`.
fn check_policy_pair(
    parser: &TreeSitterParser,
    spec: &str,
    source: &str,
    mutant_source: &str,
    spelling: &str,
    mutation: Mutation,
    diagnostic: ErrorCode,
) {
    let admitted = AdmittedFile::parse(source);
    let word = admitted.word(spelling);
    assert_eq!(admitted.file.to_chat_string(), source);
    let start = match mutation {
        Mutation::Append(_) => word.location.span().expect("located").end(),
        Mutation::Word(_) => word.location.span().expect("located").start(),
    };
    let end = word.location.span().expect("located").end();
    let inserted = match mutation {
        Mutation::Append(text) | Mutation::Word(text) => text,
    };
    assert_eq!(
        format!(
            "{}{}{}",
            source.get(..start).expect("UTF-8 prefix"),
            inserted,
            source.get(end..).expect("UTF-8 suffix")
        ),
        mutant_source,
        "{spec}: only the target changes"
    );
    let parse_errors = ErrorCollector::new();
    let mut mutated = parser.parse_chat_file_streaming(mutant_source, &parse_errors);
    if matches!(mutation, Mutation::Append(_)) {
        let mut replacements = Vec::new();
        for utterance in mutated.utterances() {
            walk_words(&utterance.main.content.content, None, &mut |item| {
                if let WordItem::ReplacedWord(replaced) = item {
                    replacements.push(&replaced.word);
                }
            });
        }
        assert_eq!(replacements.len(), 1);
        assert!(replacements[0].semantic_eq(word));
        assert_eq!(replacements[0].location, word.location);
    }
    let errors = ErrorCollector::new();
    mutated.report(
        talkbank_model::validation::ReportCoverage::complete(),
        &errors,
        TranscriptName::Anonymous,
    );
    let findings = errors.into_vec();
    let findings = talkbank_parser_tests::from_source::beyond_overlap_pairing_warnings(&findings);
    assert!(
        parse_errors.is_empty(),
        "{spec}: {:?}",
        parse_errors.to_vec()
    );
    assert_eq!(findings.len(), 1, "{spec}: {findings:?}");
    assert_eq!(findings[0].code, diagnostic);
    assert_eq!(
        mutated.unvalidated_text().into_unvalidated_string(),
        mutant_source
    );
}

/// Guards: filler and nonword feature combinations retain their distinct replacement refusals
/// Kind: transcript
/// Not a type: An admitted category and source-bound append operation do not decide which of the actual modified spellings must emit E388 or E389 at the retained word.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn category_feature_specs_keep_replacement_policy_on_the_produced_word() {
    use Mutation::Append as A;
    assert_rule_policy_pairs(
        "E388",
        ErrorCode::ReplacementOnNonword,
        &[
            (
                "nonword-with-a-form-suffix.cha",
                "replacement-on-a-nonword-with-a-form-suffix.cha",
                "&~baba@b",
                A(" [: babble]"),
            ),
            (
                "lengthened-nonword.cha",
                "replacement-on-a-lengthened-nonword.cha",
                "&~ba:",
                A(" [: babble]"),
            ),
            (
                "nonword-with-repeated-lengthening.cha",
                "replacement-on-a-nonword-with-repeated-lengthening.cha",
                "&~ba:ba:bu:",
                A(" [: babble]"),
            ),
            (
                "nonword-with-a-syllable-pause.cha",
                "replacement-on-a-nonword-with-a-syllable-pause.cha",
                "&~ba^ba",
                A(" [: babble]"),
            ),
            (
                "nonword-with-two-syllable-pauses.cha",
                "replacement-on-a-nonword-with-two-syllable-pauses.cha",
                "&~ba^ba^ba",
                A(" [: babble]"),
            ),
            (
                "nonword-with-four-syllable-pauses.cha",
                "replacement-on-a-nonword-with-four-syllable-pauses.cha",
                "&~ba^ba^ba^ba^ba",
                A(" [: babble]"),
            ),
            (
                "nonword-with-paired-prosodic-markers.cha",
                "replacement-on-a-nonword-with-paired-prosodic-markers.cha",
                "&~ba⁎ba:⁎",
                A(" [: babble]"),
            ),
        ],
    );
    assert_rule_policy_pairs(
        "E389",
        ErrorCode::ReplacementOnFiller,
        &[
            (
                "lengthened-filler.cha",
                "replacement-on-a-lengthened-filler.cha",
                "&-hmm:",
                A(" [: pause]"),
            ),
            (
                "filler-with-interior-lengthening.cha",
                "replacement-on-a-filler-with-interior-lengthening.cha",
                "&-h:um",
                A(" [: pause]"),
            ),
            (
                "filler-with-a-form-suffix.cha",
                "replacement-on-a-filler-with-a-form-suffix.cha",
                "&-erm@b",
                A(" [: pause]"),
            ),
        ],
    );
}

/// Guards: multiple shortening forms preserve their authored empty-content policy boundary
/// Kind: transcript
/// Not a type: The source-owned replacement range is valid, while the supplied parenthesized segments still determine whether omission normalization yields an E209 empty-spoken-content diagnostic.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn marker_omission_specs_keep_the_single_shortening_normalization_boundary() {
    use Mutation::Word as W;
    // The two overlap-point pairs carry W347 and are held until its kind is
    // settled; the CA-delimited pair is the one in the rule directory.
    assert_rule_policy_pairs(
        "E209",
        ErrorCode::EmptySpokenContent,
        &[(
            "a-ca-word-of-one-shortening.cha",
            "a-ca-word-of-two-shortenings.cha",
            "∆(near)",
            W("∆(ne)(ar)"),
        )],
    );
}

/// Guards: lengthening and repeated form suffixes preserve their independent refusal codes
/// Kind: transcript
/// Not a type: Typed control ownership binds the modified word, while the concrete shortening and appended suffix bytes must still reach E246 or E203 independently of neighboring features.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn lengthening_and_suffix_specs_preserve_their_independent_boundaries() {
    use Mutation::Word as W;
    assert_rule_policy_pairs(
        "E246",
        ErrorCode::LengtheningNotAfterSpokenMaterial,
        &[
            (
                "lengthening-after-a-spoken-syllable.cha",
                "lengthening-after-a-shortened-syllable.cha",
                "va::se",
                W("(va)::se"),
            ),
            (
                "triple-lengthening-after-a-spoken-syllable.cha",
                "triple-lengthening-after-a-shortened-syllable.cha",
                "va:::se",
                W("(va):::se"),
            ),
            (
                "lengthening-with-a-form-marker.cha",
                "lengthening-after-a-shortening-with-a-form-marker.cha",
                "va::se@b",
                W("(va)::se@b"),
            ),
            (
                "lengthening-in-a-nonword.cha",
                "lengthening-after-a-shortened-nonword-syllable.cha",
                "&~ba::ba",
                W("&~(ba)::ba"),
            ),
        ],
    );
    assert_rule_policy_pairs(
        "E203",
        ErrorCode::InvalidFormType,
        &[
            (
                "one-form-marker-before-a-part-of-speech.cha",
                "a-second-form-marker-before-a-part-of-speech.cha",
                "chirrup@o$n",
                W("chirrup@o@b$n"),
            ),
            (
                "one-form-marker-after-a-syllable-pause.cha",
                "a-second-form-marker-after-a-syllable-pause.cha",
                "chir^rup@o",
                W("chir^rup@o@b"),
            ),
            (
                "one-form-marker-after-lengthening.cha",
                "a-second-form-marker-after-lengthening.cha",
                "chirrup:@o",
                W("chirrup:@o@b"),
            ),
            (
                "one-form-marker-on-a-phonetic-form.cha",
                "a-second-form-marker-on-a-phonetic-form.cha",
                "tʃi@u$n",
                W("tʃi@u@b$n"),
            ),
        ],
    );
}
