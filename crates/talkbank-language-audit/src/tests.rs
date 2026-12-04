//! The verdict policy over the authored fixtures, with a detector double.
//!
//! Each fixture under `test-fixtures/language-audit/` is parsed for real, so
//! the runs come from the same extraction and language resolution the
//! command uses; only the detector is a stand-in. The double reads a few
//! function words per language and answers decisively (0.95 for a clear
//! majority, an even split on a tie), so a test states what the policy does
//! with a detector's answers, not how well lingua detects.

use unicode_script::{Script, UnicodeScript};

use lingua::Language;

use super::*;
use talkbank_model::model::DeclaredRole;
use talkbank_transform::language_tagging::UnmarkedEvidence;
use talkbank_transform::parse_source_with_parser;
use talkbank_transform::redundant_precode::PrecodeEvidence;

/// Function words the double recognizes, per language. A word may belong to
/// several languages (`la` is Italian and Spanish); the double counts it for
/// each one it is choosing among.
const LEXICON: &[(Language, &[&str])] = &[
    (
        Language::German,
        &[
            "was", "du", "denn", "ich", "das", "ist", "nicht", "mir", "die", "dem", "im", "dann",
            "sie", "zu", "wir", "und",
        ],
    ),
    (
        Language::Italian,
        &["la", "nel", "con", "il", "dove", "le", "sono"],
    ),
    (
        Language::English,
        &[
            "the", "you", "it", "and", "for", "to", "with", "is", "in", "we", "not", "that", "a",
            "my", "i", "am", "where", "your",
        ],
    ),
    (
        Language::Spanish,
        &[
            "el",
            "por",
            "yo",
            "al",
            "mi",
            "que",
            "en",
            "la",
            "con",
            // Long enough to be judged on its own, for a bare `@s` word.
            "desafortunadamente",
        ],
    ),
    (
        Language::Croatian,
        &[
            "je", "sam", "u", "li", "mi", "te", "se", "s", "ga", "ne", "onda", "sada", "tu", "kod",
            "na", "jako", "mogu",
        ],
    ),
    (Language::French, &["oui", "non", "merci"]),
    // One word long enough to be judged on its own, for a bare `@s` word.
    (Language::Catalan, &["desgraciadament"]),
];

/// A detector that counts function words among its languages.
struct Double {
    among: Vec<Detectable>,
}

impl LanguageDetector for Double {
    fn scores(&self, text: &JudgeableText<'_>) -> Result<Option<Scores>, NotAProbability> {
        let mut counts: Vec<(Detectable, usize)> = Vec::new();
        for word in text.as_str().split(' ') {
            let lower = word.to_lowercase();
            let han = word
                .chars()
                .any(|character| character.script() == Script::Han);
            for &language in &self.among {
                // Han script stands for Chinese; every other language is
                // known by its function words.
                let known = (language == Detectable::CHINESE && han)
                    || LEXICON.iter().any(|(entry, words)| {
                        *entry == language.language() && words.contains(&lower.as_str())
                    });
                if known {
                    match counts.iter_mut().find(|(seen, _)| *seen == language) {
                        Some((_, count)) => *count += 1,
                        None => counts.push((language, 1)),
                    }
                }
            }
        }
        counts.sort_by_key(|count| std::cmp::Reverse(count.1));
        let scored = match counts.as_slice() {
            [] => Vec::new(),
            [(only, _)] => vec![(*only, 1.0)],
            [(first, top), (second, next), ..] if top > next => {
                vec![(*first, 0.95), (*second, 0.05)]
            }
            [(first, _), (second, _), ..] => vec![(*first, 0.5), (*second, 0.5)],
        };
        Scores::admit(scored)
    }
}

/// An open detector that gives one authored answer for any text.
struct OpenAnswer(Vec<(Detectable, f64)>);

impl LanguageDetector for OpenAnswer {
    fn scores(&self, _text: &JudgeableText<'_>) -> Result<Option<Scores>, NotAProbability> {
        Scores::admit(self.0.iter().copied())
    }
}

/// The double's family: function-word detectors per file, and a fixed open
/// answer.
struct Doubles {
    open: OpenAnswer,
}

impl Doubles {
    fn open_says(answer: &[(Detectable, f64)]) -> Self {
        Self {
            open: OpenAnswer(answer.to_vec()),
        }
    }
}

impl DetectorFamily for Doubles {
    fn among(&self, candidates: &Candidates) -> Box<dyn LanguageDetector + '_> {
        Box::new(Double {
            among: candidates.iter().collect(),
        })
    }

    fn open(&self) -> &dyn LanguageDetector {
        &self.open
    }
}

/// Parse one fixture without errors and hand it to `read`.
fn with_fixture<T>(
    name: &str,
    read: impl FnOnce(&talkbank_transform::ErrorFreeSourceChat<'_>) -> T,
) -> T {
    let path = talkbank_repo::root()
        .expect("chatter checkout")
        .join("test-fixtures/language-audit")
        .join(name);
    let source = std::fs::read_to_string(&path).expect("fixture readable");
    let parser = talkbank_parser::TreeSitterParser::new().expect("parser");
    let file = parse_source_with_parser(&parser, &source)
        .admit_error_free(&talkbank_model::NullErrorSink)
        .expect("fixture parses without error");
    read(&file)
}

/// Audit one fixture with `detectors`.
fn audit_fixture(name: &str, detectors: &dyn DetectorFamily) -> LanguageAudit {
    with_fixture(name, |file| {
        audit_transcript(file, detectors).expect("fixture declares its languages")
    })
}

/// Read the precodes of one fixture with `detectors`.
fn vet_fixture(name: &str, detectors: &dyn DetectorFamily) -> PrecodeVetting {
    with_fixture(name, |file| {
        vet_precodes(file, detectors).expect("fixture declares its languages")
    })
}

/// Read the unmarked utterances of one fixture with `detectors`.
fn vet_unmarked_fixture(name: &str, detectors: &dyn DetectorFamily) -> UnmarkedVetting {
    with_fixture(name, |file| {
        vet_unmarked(file, detectors).expect("fixture declares its languages")
    })
}

/// Compare the `@Languages` orders of one fixture with the double, which
/// reads only the declared languages here (the open answer is unused).
fn orders_fixture(name: &str) -> OrderAssessment {
    let detectors = Doubles::open_says(&[]);
    with_fixture(name, |file| {
        assess_orders(file, &detectors).expect("fixture declares its languages")
    })
    .assessment
}

/// Read the bare-`@s` words of one fixture with the double.
fn shortcuts_fixture(name: &str) -> ShortcutVetting {
    let detectors = Doubles::open_says(&[]);
    with_fixture(name, |file| {
        read_shortcuts(file, &detectors).expect("fixture declares its languages")
    })
}

/// The comparison of an assessed file.
fn compared(assessment: &OrderAssessment) -> &OrdersCompared {
    match assessment {
        OrderAssessment::Assessed(compared) => compared,
        OrderAssessment::Abstained(reason) => panic!("expected an assessment, got {reason:?}"),
    }
}

/// An order of codes.
fn order(codes: &[&str]) -> Vec<talkbank_model::model::LanguageCode> {
    codes.iter().map(|text| code(text)).collect()
}

/// The codes of an order.
fn codes_of(order: &HeaderOrder) -> Vec<talkbank_model::model::LanguageCode> {
    order.iter().cloned().collect()
}

/// Each precode's line, role and evidence, for comparing a vetting.
fn readings(vetting: &PrecodeVetting) -> Vec<(usize, Option<DeclaredRole>, PrecodeEvidence)> {
    vetting
        .items
        .iter()
        .map(|verdict| {
            (
                verdict.line().get().get(),
                verdict.role(),
                verdict.evidence(),
            )
        })
        .collect()
}

fn code(text: &str) -> talkbank_model::model::LanguageCode {
    talkbank_model::model::LanguageCode::new(text).expect("code")
}

// Test state language-audit-fixture-state: reads one committed fixture from
// test-fixtures/language-audit/ and builds an in-memory parser and detector
// double; nothing is written.

/// Guards: a transcript whose `@Languages` order is reversed (`ita, deu` with untagged German
///   lines and `[- ita]` Italian lines) is reported as `default-language-mismatch` naming German,
///   with line-numbered examples; this is the case E780 surfaced only where Italian was tagged.
/// Kind: policy
/// Not a type: which declared language wins a vote is a decision over the detector's answers
///   for many runs; the types admit any vote count, and the threshold is the policy under test.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn reversed_declaration_is_a_default_language_mismatch() {
    let audit = audit_fixture(
        "reversed-languages.cha",
        &Doubles::open_says(&[(Detectable::from(Language::German), 0.9)]),
    );
    let DefaultLanguageFinding::Mismatch {
        primary,
        winner,
        examples,
        ..
    } = &audit.default_language
    else {
        panic!("expected a mismatch, got {:?}", audit.default_language);
    };
    assert_eq!(primary, &code("ita"));
    assert_eq!(winner, &Detected::Language(code("deu")));
    assert_eq!(examples.len(), MAX_EXAMPLES);
    assert_eq!(examples[0].line.get().get(), 7);
    assert_eq!(audit.verdicts(), vec![Verdict::DefaultLanguageMismatch]);
    // The `[- ita]` lines are Italian, as tagged.
    assert!(matches!(
        audit.tags,
        TagFinding::NoneFound { tagged_runs: 3 }
    ));
}

/// Guards: a correctly ordered bilingual file (English untagged, Spanish under `[- spa]`, one
///   `@s` word) raises no verdict, and the one-word `@s` run abstains as too short rather than
///   being judged.
/// Kind: policy
/// Not a type: agreement between labels and detector answers is a run-time observation over
///   the file's words; the false-alarm boundary is the thresholds' policy.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn correctly_ordered_bilingual_file_raises_nothing() {
    let audit = audit_fixture(
        "ordered-bilingual.cha",
        &Doubles::open_says(&[(Detectable::from(Language::English), 0.9)]),
    );
    assert_eq!(audit.verdicts(), Vec::<Verdict>::new());
    assert!(matches!(
        audit.default_language,
        DefaultLanguageFinding::Consistent { .. }
    ));
    assert!(matches!(
        audit.undeclared_language,
        UndeclaredFinding::WithinDeclaration {
            detected,
            ..
        } if detected == Detectable::from(Language::English)
    ));
    assert_eq!(audit.runs.unjudged.too_short, 1, "the agua@s run");
}

/// Guards: in a `jpn, eng` file written in romaji, no Latin-script run is judged (all ten,
///   unmarked and `[- eng]` alike, are counted as possibly romanized) and the undeclared check
///   abstains naming `jpn`, because Japanese's model reads only Japanese script; the corpus run
///   of 2026-12-02 reported romaji Japanese as Swahili or English before this rule.
/// Kind: policy
/// Not a type: whether a run's letters are mostly Latin is a property of its text, found by
///   counting; which declared languages a Latin run could be is the policy under test.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn romanized_text_is_not_judged_by_a_model_for_another_script() {
    let audit = audit_fixture(
        "romanized.cha",
        &Doubles::open_says(&[(Detectable::from(Language::Swahili), 0.95)]),
    );
    assert_eq!(audit.runs.unjudged.romanized, 10);
    assert_eq!(audit.runs.judged, 0);
    assert!(matches!(
        &audit.undeclared_language,
        UndeclaredFinding::Abstained(FileAbstention::Romanized { code: named }) if *named == code("jpn")
    ));
    assert_eq!(audit.verdicts(), Vec::<Verdict>::new());
}

/// Guards: a file whose unmarked lines are half English and half Spanish under `@Languages:
///   eng, spa` is `mixed-default-language`, with examples drawn only from the Spanish lines; it
///   is neither called consistent (half its unmarked lines carry the wrong label) nor a
///   mismatch (reordering `@Languages` would mislabel the other half).
/// Kind: policy
/// Not a type: whether any declared language holds the unmarked lines clearly is a share of
///   the detector's answers over many runs; the threshold between the three outcomes is the
///   policy under test.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn half_and_half_default_lines_are_mixed() {
    let audit = audit_fixture(
        "mixed-default.cha",
        &Doubles::open_says(&[(Detectable::from(Language::English), 0.9)]),
    );
    let DefaultLanguageFinding::Mixed {
        primary, examples, ..
    } = &audit.default_language
    else {
        panic!("expected mixed, got {:?}", audit.default_language);
    };
    assert_eq!(primary, &code("eng"));
    // The first Spanish line is line 8; every example is a Spanish line
    // (the even lines 8 to 16).
    assert_eq!(examples.len(), MAX_EXAMPLES);
    assert!(
        examples
            .iter()
            .map(|example| example.line.get().get())
            .all(|line| line % 2 == 0 && (8..=16).contains(&line)),
        "examples are the Spanish lines: {examples:?}"
    );
    assert_eq!(audit.verdicts(), vec![Verdict::MixedDefaultLanguage]);
}

/// Guards: a run whose precode names the wrong declared language (Croatian lines under
///   `[- eng]`) is reported as `tag-mismatch` with its label, the detected language and its line,
///   while a correctly tagged English line is not.
/// Kind: policy
/// Not a type: whether a mark matches its words is an observation about text, not structure.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn a_mistagged_precode_run_is_a_tag_mismatch() {
    let audit = audit_fixture(
        "mistagged-run.cha",
        &Doubles::open_says(&[(Detectable::from(Language::Croatian), 0.9)]),
    );
    assert_eq!(audit.verdicts(), vec![Verdict::TagMismatch]);
    let TagFinding::Mismatches { mismatches } = &audit.tags else {
        panic!("expected mismatches, got {:?}", audit.tags);
    };
    let found: Vec<_> = mismatches
        .iter()
        .map(|mismatch| {
            (
                mismatch.label.provenance,
                mismatch.label.code.as_str().to_owned(),
                mismatch.detected.clone(),
                mismatch.example.line.get().get(),
            )
        })
        .collect();
    assert_eq!(
        found,
        vec![
            (
                Provenance::Precode,
                "eng".to_owned(),
                Detected::Language(code("hrv")),
                16
            ),
            (
                Provenance::Precode,
                "eng".to_owned(),
                Detected::Language(code("hrv")),
                17
            ),
        ]
    );
}

/// Guards: a `zho, yue` file abstains from the default-language check as undecidable (one
///   Chinese model cannot separate them), a `[- yue]` run holding a Cantonese-only character
///   agrees with its mark, and one without such a character abstains as undecidable.
/// Kind: policy
/// Not a type: which Sinitic language Han text is written in is a property of its characters;
///   the inseparable pair is typed, and what the Cantonese rule decides is the policy.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn cantonese_and_mandarin_together_are_undecidable() {
    let audit = audit_fixture(
        "cantonese-mandarin.cha",
        &Doubles::open_says(&[(Detectable::CHINESE, 1.0)]),
    );
    let DefaultLanguageFinding::Abstained(FileAbstention::Undecidable { languages }) =
        &audit.default_language
    else {
        panic!(
            "expected an undecidable abstention, got {:?}",
            audit.default_language
        );
    };
    let codes: Vec<_> = languages.iter().map(|code| code.as_str()).collect();
    assert_eq!(codes, ["zho", "yue"]);
    assert!(matches!(
        audit.tags,
        TagFinding::NoneFound { tagged_runs: 3 }
    ));
    assert_eq!(
        audit.runs.unjudged.undecidable, 1,
        "the [- yue] line without 嘅 唔 咗 ..."
    );
    assert_eq!(audit.verdicts(), Vec::<Verdict>::new());
}

/// Guards: short utterances are never judged: every run abstains as too short, the default
///   check abstains for too few judged runs, and the open check abstains for too little text.
/// Kind: policy
/// Not a type: a run's length in letters is measured from its text at run time.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn short_utterances_abstain_as_too_short() {
    let audit = audit_fixture(
        "short-utterances.cha",
        &Doubles::open_says(&[(Detectable::from(Language::English), 1.0)]),
    );
    assert_eq!(audit.runs.runs, 6);
    assert_eq!(audit.runs.unjudged.too_short, 6);
    assert_eq!(audit.runs.judged, 0);
    assert!(matches!(
        audit.default_language,
        DefaultLanguageFinding::Abstained(FileAbstention::TooFewJudgedRuns { judged: 0, .. })
    ));
    assert!(matches!(
        audit.undeclared_language,
        UndeclaredFinding::Abstained(FileAbstention::TooShort(_))
    ));
    assert_eq!(audit.verdicts(), Vec::<Verdict>::new());
}

/// Guards: the open detector's answer decides check 2 by language family: a confident
///   undeclared language is `undeclared-language`, a weak one is only `unclear`, and Bosnian
///   read in a Croatian file counts as declared because the detector cannot separate them.
/// Kind: policy
/// Not a type: the family sum and its threshold are decisions over detector scores.
/// State: reads one committed fixture per case and builds an in-memory parser; no writes.
/// Concurrency: none
#[test]
fn open_detector_answers_decide_the_undeclared_check() {
    let undeclared = audit_fixture(
        "ordered-bilingual.cha",
        &Doubles::open_says(&[
            (Detectable::from(Language::Swedish), 0.9),
            (Detectable::from(Language::English), 0.1),
        ]),
    );
    assert!(matches!(
        undeclared.undeclared_language,
        UndeclaredFinding::Undeclared {
            detected,
            ..
        } if detected == Detectable::from(Language::Swedish)
    ));
    assert_eq!(undeclared.verdicts(), vec![Verdict::UndeclaredLanguage]);

    let unclear = audit_fixture(
        "ordered-bilingual.cha",
        &Doubles::open_says(&[
            (Detectable::from(Language::Swedish), 0.6),
            (Detectable::from(Language::English), 0.4),
        ]),
    );
    assert!(matches!(
        unclear.undeclared_language,
        UndeclaredFinding::Unclear {
            detected,
            ..
        } if detected == Detectable::from(Language::Swedish)
    ));

    let kin = audit_fixture(
        "mistagged-run.cha",
        &Doubles::open_says(&[
            (Detectable::from(Language::Bosnian), 0.5),
            (Detectable::from(Language::Croatian), 0.45),
            (Detectable::from(Language::Slovene), 0.05),
        ]),
    );
    let UndeclaredFinding::WithinDeclaration {
        detected,
        confidence,
    } = kin.undeclared_language
    else {
        panic!(
            "expected within the declaration, got {:?}",
            kin.undeclared_language
        );
    };
    assert_eq!(detected, Detectable::from(Language::Bosnian));
    assert!((confidence.value() - 0.95).abs() < 1e-9);
}

/// Guards: the confidence admission refuses NaN and values outside `[0, 1]`, so a faulty
///   detector score becomes a counted fault rather than a clamped vote.
/// Kind: boundary
/// Not a type: a float's range is a run-time property of the detector's output.
/// State: none
/// Concurrency: none
#[test]
fn confidence_admits_only_probabilities() {
    assert!(Confidence::new(0.0).is_ok());
    assert!(Confidence::new(1.0).is_ok());
    assert!(Confidence::new(f64::NAN).is_err());
    assert!(Confidence::new(-0.1).is_err());
    assert!(Confidence::new(1.5).is_err());
}

/// Guards: letters are counted by kind (a Han character weighs three letters, punctuation and
///   digits nothing), which is what lets four Han characters meet the same minimum as a short
///   English clause.
/// Kind: policy
/// Not a type: a character's script is a property of its code point, read at run time.
/// State: none
/// Concurrency: none
#[test]
fn letters_are_weighed_by_script() {
    let han = LetterCount::of("我要吃苹果");
    assert_eq!((han.alphabetic(), han.syllabic(), han.weight()), (0, 5, 15));
    let latin = LetterCount::of("où ? 42 , ok");
    assert_eq!((latin.alphabetic(), latin.syllabic()), (4, 0));
    assert!(LetterCount::of("我要吃果").meets(MIN_RUN_LETTERS));
    assert!(!LetterCount::of("look at it").meets(MIN_RUN_LETTERS));
}

/// Guards: in the reversed `ita, deu` fixture every `[- ita]` precode is redundant (role
///   `primary`, E780) and its Italian utterance is confirmed as the named language, by the line of
///   the precode token; the vetting carries the digest of the exact bytes read.
/// Kind: policy
/// Not a type: whether an utterance is in the language its precode names is the detector's
///   answer on its words; the role and evidence enums are typed, the decision is the policy.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn redundant_precodes_on_their_own_language_are_confirmed() {
    let vetting = vet_fixture(
        "reversed-languages.cha",
        &Doubles::open_says(&[(Detectable::from(Language::German), 0.9)]),
    );
    assert_eq!(
        readings(&vetting),
        vec![
            (17, Some(DeclaredRole::Primary), PrecodeEvidence::Confirmed),
            (18, Some(DeclaredRole::Primary), PrecodeEvidence::Confirmed),
            (19, Some(DeclaredRole::Primary), PrecodeEvidence::Confirmed),
        ]
    );
    let source = std::fs::read_to_string(
        talkbank_repo::root()
            .expect("chatter checkout")
            .join("test-fixtures/language-audit/reversed-languages.cha"),
    )
    .expect("fixture readable");
    assert_eq!(
        vetting.source,
        talkbank_transform::language_vetting::SourceDigest::of(&source)
    );
}

/// Guards: a switching precode (`[- eng]`, role `secondary`) over Croatian words reads as the
///   other declared language and is contradicted, while one over English words is confirmed.
/// Kind: policy
/// Not a type: agreement between a precode and its words is an observation about text.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn a_precode_over_another_declared_language_is_contradicted() {
    let vetting = vet_fixture(
        "mistagged-run.cha",
        &Doubles::open_says(&[(Detectable::from(Language::Croatian), 0.9)]),
    );
    assert_eq!(
        readings(&vetting),
        vec![
            (
                15,
                Some(DeclaredRole::Secondary),
                PrecodeEvidence::Confirmed
            ),
            (
                16,
                Some(DeclaredRole::Secondary),
                PrecodeEvidence::Contradicted
            ),
            (
                17,
                Some(DeclaredRole::Secondary),
                PrecodeEvidence::Contradicted
            ),
        ]
    );
    assert!(matches!(
        vetting.items[1].reading(),
        LabelReading::OtherDeclared { detected: Detected::Language(found), .. } if *found == code("hrv")
    ));
}

/// Guards: with a single declared language the file's own detector cannot choose, so the open
///   detector decides: a confident English reading confirms `[- eng]`, a weak one leaves it
///   unjudged, a confident undeclared language contradicts it, and a one-word utterance is too
///   short to judge whatever the detectors say.
/// Kind: policy
/// Not a type: which detector decides depends on how many declared languages the detector
///   models, counted per file at run time; the readings are the policy under test.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn one_declared_language_is_read_by_the_open_detector() {
    let confident = vet_fixture(
        "one-language-precodes.cha",
        &Doubles::open_says(&[(Detectable::from(Language::English), 0.95)]),
    );
    assert_eq!(
        readings(&confident),
        vec![
            (8, Some(DeclaredRole::Primary), PrecodeEvidence::Confirmed),
            (9, Some(DeclaredRole::Primary), PrecodeEvidence::Unjudged),
        ]
    );
    assert!(matches!(
        confident.items[1].reading(),
        LabelReading::NotJudged {
            reason: ReadingAbstention::TooShort
        }
    ));

    let weak = vet_fixture(
        "one-language-precodes.cha",
        &Doubles::open_says(&[(Detectable::from(Language::English), 0.6)]),
    );
    assert!(matches!(
        weak.items[0].reading(),
        LabelReading::NotConfident { leaning: Detected::Language(found), .. } if *found == code("eng")
    ));

    let undeclared = vet_fixture(
        "one-language-precodes.cha",
        &Doubles::open_says(&[(Detectable::from(Language::Swedish), 0.9)]),
    );
    assert!(matches!(
        undeclared.items[0].reading(),
        LabelReading::Undeclared { detected, .. } if *detected == Detectable::from(Language::Swedish)
    ));
    assert_eq!(
        undeclared.items[0].evidence(),
        PrecodeEvidence::Contradicted
    );
}

/// Guards: codes the detector reads as one language (`zho, yue`) never confirm a precode just
///   because that one language was detected: Mandarin text under `[- zho]` is undecidable, Han
///   text with Cantonese-only characters under `[- zho]` reads as `yue` and contradicts it, and
///   under `[- yue]` the same evidence confirms it.
/// Kind: policy
/// Not a type: the declaration reaches the detector as one language only after the plan maps
///   codes to detector languages, per file at run time; the Cantonese rule reads characters.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn codes_read_as_one_language_are_separated_only_by_the_cantonese_rule() {
    let vetting = vet_fixture(
        "sinitic-precodes.cha",
        &Doubles::open_says(&[(Detectable::CHINESE, 1.0)]),
    );
    assert_eq!(
        readings(&vetting),
        vec![
            (7, Some(DeclaredRole::Primary), PrecodeEvidence::Unjudged),
            (
                8,
                Some(DeclaredRole::Primary),
                PrecodeEvidence::Contradicted
            ),
            (9, Some(DeclaredRole::Secondary), PrecodeEvidence::Confirmed),
        ]
    );
    assert!(matches!(
        vetting.items[0].reading(),
        LabelReading::NotJudged {
            reason: ReadingAbstention::Undecidable
        }
    ));
    assert!(matches!(
        vetting.items[1].reading(),
        LabelReading::OtherDeclared { detected: Detected::Language(found), .. } if *found == code("yue")
    ));
}

/// Guards: every unmarked utterance is read against the primary language: in the `eng, spa`
///   fixture whose untagged lines alternate, the English ones are in force and the Spanish ones
///   are `declared: spa`, the only evidence a tag is made from; when the open detector reads a
///   confident undeclared language, an unmarked utterance is `other`, never a declared code.
///   Precoded utterances get no unmarked record.
/// Kind: policy
/// Not a type: which language an utterance's words are in is the detector's answer on text;
///   the evidence enum is typed, the mapping from readings to it is the policy under test.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn unmarked_utterances_are_read_against_the_primary() {
    let vetting = vet_unmarked_fixture(
        "mixed-default.cha",
        &Doubles::open_says(&[(Detectable::from(Language::English), 0.6)]),
    );
    assert_eq!(vetting.primary, code("eng"));
    let seen: Vec<_> = vetting
        .vetting
        .items
        .iter()
        .map(|verdict| (verdict.line().get().get(), verdict.evidence().clone()))
        .collect();
    let spa = || UnmarkedEvidence::Declared(code("spa"));
    assert_eq!(
        seen,
        vec![
            (7, UnmarkedEvidence::InForce),
            (8, spa()),
            (9, UnmarkedEvidence::InForce),
            (10, spa()),
            (11, UnmarkedEvidence::InForce),
            (12, spa()),
            (13, UnmarkedEvidence::InForce),
            (14, spa()),
            (15, UnmarkedEvidence::InForce),
            (16, spa()),
        ]
    );

    let undeclared = vet_unmarked_fixture(
        "reversed-languages.cha",
        &Doubles::open_says(&[(Detectable::from(Language::Swedish), 0.9)]),
    );
    let lines: Vec<_> = undeclared
        .vetting
        .items
        .iter()
        .map(|verdict| verdict.line().get().get())
        .collect();
    assert_eq!(lines, (7..=16).collect::<Vec<_>>());
    assert!(
        undeclared
            .vetting
            .items
            .iter()
            .all(|verdict| *verdict.evidence() == UnmarkedEvidence::Other)
    );
}

/// Guards: a reorder is proposed only for the one order with strictly the fewest contradicted
///   computed languages: the reversed `ita, deu` file, whose ten German unmarked runs every
///   order but `deu, ita` contradicts, is proposed `deu, ita` with ten judged; and in a
///   `spa, cat, eng` file of English lines, the two English-first orders agree on every run, and
///   the one bare `@s` word long enough to read (Catalan) decides between them: under
///   `eng, cat, spa` it is Catalan, under `eng, spa, cat` Spanish, so the third code's place is
///   decided by the word, and the codes not chosen keep the transcriber's relative order.
/// Kind: policy
/// Not a type: which order the words support is the detector's answers counted per order; the
///   types make every order a permutation and the outcome an enum, the counting is the policy.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn the_one_order_with_fewest_contradictions_is_proposed() {
    let reversed = orders_fixture("reversed-languages.cha");
    let OrderProposal::Reorder {
        order: proposed,
        contradicted,
        transcriber_contradicted,
        judged,
    } = &compared(&reversed).proposal
    else {
        panic!("expected a reorder, got {reversed:?}");
    };
    assert_eq!(codes_of(proposed), order(&["deu", "ita"]));
    assert_eq!(
        (*contradicted, *transcriber_contradicted, *judged),
        (0, 10, 10)
    );

    let decided = orders_fixture("third-code-order-decided.cha");
    let decided = compared(&decided);
    assert_eq!(
        codes_of(decided.transcriber.order()),
        order(&["spa", "cat", "eng"])
    );
    let contradicted: Vec<_> = decided
        .alternatives
        .iter()
        .map(|reading| (codes_of(reading.order()), reading.contradicted()))
        .collect();
    assert_eq!(
        contradicted,
        vec![
            (order(&["spa", "eng", "cat"]), 10),
            (order(&["cat", "spa", "eng"]), 10),
            (order(&["cat", "eng", "spa"]), 10),
            (order(&["eng", "spa", "cat"]), 1),
            (order(&["eng", "cat", "spa"]), 0),
        ]
    );
    assert_eq!(decided.transcriber.contradicted(), 9);
    assert_eq!(decided.transcriber.shortcut_words().judgements.judged, 1);
    assert!(matches!(
        &decided.proposal,
        OrderProposal::Reorder { order: proposed, .. }
            if codes_of(proposed) == order(&["eng", "cat", "spa"])
    ));
}

/// Guards: best orders that share one first code are not a reason to stand: the one that
///   promotes that code and keeps the transcriber's relative order of the others is proposed.
///   In the `spa, cat, eng` English file whose only bare `@s` word, `gat`, is too short, both
///   English-first orders contradict nothing (the word is unjudged under every order, never
///   agreeing), and `eng, spa, cat`, the promotion of `eng`, is proposed over `eng, cat, spa`.
///   A tie the rule cannot break stands and is named: in the `deu, spa, cat, eng` English file,
///   a Spanish and a Catalan bare `@s` word leave `eng, spa, deu, cat` and `eng, cat, deu, spa`
///   at one contradiction each, and the promotion `eng, deu, spa, cat` (both words German) is
///   not among them.
/// Kind: policy
/// Not a type: which orders tie is a property of the counts over the detector's answers; the
///   orders are permutations and the outcome an enum, choosing among the tied is the policy.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn a_tie_on_one_first_code_proposes_its_promotion() {
    let tied = orders_fixture("third-code-order-tied.cha");
    let tied = compared(&tied);
    let OrderProposal::Reorder {
        order: proposed,
        contradicted,
        transcriber_contradicted,
        ..
    } = &tied.proposal
    else {
        panic!("expected a reorder, got {:?}", tied.proposal);
    };
    assert_eq!(codes_of(proposed), order(&["eng", "spa", "cat"]));
    assert_eq!((*contradicted, *transcriber_contradicted), (0, 9));
    assert!(tied.alternatives.iter().any(|reading| {
        codes_of(reading.order()) == order(&["eng", "cat", "spa"]) && reading.contradicted() == 0
    }));
    for reading in std::iter::once(&tied.transcriber).chain(&tied.alternatives) {
        let words = reading.shortcut_words();
        assert_eq!(
            (words.judgements.judged, words.judgements.unjudged.too_short),
            (0, 1),
            "the bare gat@s word under {:?}",
            reading.order()
        );
    }

    let unbroken = orders_fixture("unbroken-order-tie.cha");
    let unbroken = compared(&unbroken);
    let OrderProposal::Stands(StandReason::Tied {
        contradicted,
        transcriber_contradicted,
        orders,
    }) = &unbroken.proposal
    else {
        panic!("expected a tie, got {:?}", unbroken.proposal);
    };
    assert_eq!((*contradicted, *transcriber_contradicted), (1, 10));
    assert_eq!(
        orders.iter().map(codes_of).collect::<Vec<_>>(),
        vec![
            order(&["eng", "spa", "deu", "cat"]),
            order(&["eng", "cat", "deu", "spa"])
        ]
    );
}

/// Guards: the transcriber's order stands when nothing beats it: when it is already fewest (the
///   correctly ordered `eng, spa` file), and with too few judged items (one-word utterances).
/// Kind: policy
/// Not a type: a shortage or a lead is a property of the counts over the detector's answers;
///   the stand reasons are typed, deciding which applies is the policy.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn the_transcriber_order_stands_without_evidence_against_it() {
    let ordered = orders_fixture("ordered-bilingual.cha");
    assert!(
        matches!(
            compared(&ordered).proposal,
            OrderProposal::Stands(StandReason::Fewest { contradicted: 0 })
        ),
        "{ordered:?}"
    );

    let short = orders_fixture("short-utterances.cha");
    assert!(
        matches!(
            compared(&short).proposal,
            OrderProposal::Stands(StandReason::TooFewJudged { judged: 0, required })
                if required == MIN_JUDGED_DEFAULT_RUNS
        ),
        "{short:?}"
    );
}

/// Guards: a reorder needs the transcriber's order to be clearly wrong, not merely beaten: in
///   the `ita, deu` file with seven German and four Italian unmarked lines, `deu, ita`
///   contradicts four runs against the transcriber's seven, but check 1 finds the lines mixed
///   (seven of eleven is under three quarters), so the order stands `not_clearly_wrong`,
///   carrying the very finding `--format json` reports for the file, and the shortcuts view's
///   `proposed` order is the transcriber's.
/// Kind: policy
/// Not a type: whether the unmarked lines are clearly in another language is check 1's share
///   of the detector's answers; the finding that blocks a reorder is typed (`NotAMismatch` is
///   never a mismatch), deciding it is the policy.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn a_reorder_needs_the_transcriber_order_clearly_wrong() {
    let mixed = orders_fixture("mixed-default-order.cha");
    let mixed = compared(&mixed);
    assert_eq!(mixed.transcriber.contradicted(), 7);
    let [alternative] = mixed.alternatives.as_slice() else {
        panic!("expected one alternative, got {:?}", mixed.alternatives);
    };
    assert_eq!(
        (codes_of(alternative.order()), alternative.contradicted()),
        (order(&["deu", "ita"]), 4)
    );
    let OrderProposal::Stands(StandReason::NotClearlyWrong { default_language }) =
        &mixed.proposal
    else {
        panic!("expected not_clearly_wrong, got {:?}", mixed.proposal);
    };
    let audit = audit_fixture("mixed-default-order.cha", &Doubles::open_says(&[]));
    assert!(
        matches!(audit.default_language, DefaultLanguageFinding::Mixed { .. }),
        "{:?}",
        audit.default_language
    );
    assert_eq!(*default_language.finding(), audit.default_language);

    let vetting = shortcuts_fixture("mixed-default-order.cha");
    let ShortcutReadings::Read(read) = &vetting.readings else {
        panic!("expected readings, got {:?}", vetting.readings);
    };
    assert_eq!(codes_of(&read.proposed), order(&["ita", "deu"]));
}

/// Guards: an order whose first code the detector has no model for (`glg`) judges none of the
///   unmarked runs, so its zero contradictions are not comparable: it stands `not_comparable`
///   with every confidently read run blocked, and is never proposed; the two Spanish-first
///   orders tie, and the promotion of `spa`, `spa, eng, glg`, is proposed.
/// Kind: policy
/// Not a type: whether a label blocks a confident reading depends on the detector's answer for
///   the text at run time; the standing is typed, comparing only like with like is the policy.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn an_order_that_judges_less_is_not_comparable() {
    let assessment = orders_fixture("unmodelled-code-order.cha");
    let assessment = compared(&assessment);
    for reading in &assessment.alternatives {
        let blocked = matches!(
            reading.standing(),
            Standing::NotComparable {
                blocked_runs: 9,
                blocked_words: 0
            }
        );
        assert_eq!(
            blocked,
            reading.order().first() == &code("glg"),
            "{:?}",
            reading.order()
        );
    }
    assert!(
        matches!(
            &assessment.proposal,
            OrderProposal::Reorder { order: proposed, .. }
                if codes_of(proposed) == order(&["spa", "eng", "glg"])
        ),
        "{:?}",
        assessment.proposal
    );
}

/// Guards: a reorder changes what a bare `@s` word means, and both readings are shown: in the
///   `spa, cat, eng` file of English lines, the Spanish word `desafortunadamente@s` in a
///   `[- cat]` utterance is Spanish under the transcriber's order (agreeing with the detector)
///   and English under the proposed `eng, cat, spa` (contradicted), with the utterance's
///   language (the precode) and the detector's reading beside them; and `eng, spa, cat`, under
///   which the `[- cat]` utterance is in the third code and the word has no language (E248),
///   is never proposed.
/// Kind: policy
/// Not a type: what a bare `@s` means under each order is the model's resolution of this file's
///   words; the views are typed, pairing each word with both orders is what is checked.
/// State: [language-audit-fixture-state]
/// Concurrency: none
#[test]
fn bare_shortcut_words_are_read_under_both_orders() {
    let vetting = shortcuts_fixture("shortcut-orders.cha");
    let ShortcutReadings::Read(read) = &vetting.readings else {
        panic!("expected readings, got {:?}", vetting.readings);
    };
    assert_eq!(codes_of(&read.proposed), order(&["eng", "cat", "spa"]));
    let [item] = read.items.as_slice() else {
        panic!("expected one bare @s word, got {:?}", read.items);
    };
    assert_eq!(
        (item.line.get().get(), item.word.as_str(), item.scope),
        (
            16,
            "desafortunadamente",
            talkbank_model::ShortcutScope::Word
        )
    );
    let precoded_cat = talkbank_model::UtteranceLanguage::ResolvedTierScoped { code: code("cat") };
    let under = |code_text: &str, judgement: Judgement| WordUnderOrder {
        utterance: precoded_cat.clone(),
        word: WordResolution::Resolved(ResolvedWord {
            code: code(code_text),
            judgement,
        }),
    };
    assert_eq!(item.transcriber, under("spa", Judgement::Agrees));
    assert_eq!(item.proposed, under("eng", Judgement::Contradicted));
    assert!(matches!(
        &item.detector,
        WordDetection::Read { detected: Detected::Language(spa), .. } if *spa == code("spa")
    ));

    let assessment = orders_fixture("shortcut-orders.cha");
    let unresolving = compared(&assessment)
        .alternatives
        .iter()
        .find(|reading| codes_of(reading.order()) == order(&["eng", "spa", "cat"]))
        .expect("the eng, spa, cat order");
    assert_eq!(
        unresolving.standing(),
        Standing::LeavesShortcutsUnresolved { words: 1 }
    );
}
