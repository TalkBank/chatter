//! Prelude integration consumes admitted token edits, never independent ranges.
//! File policies, lowering diagnostics and strict fragment admission stay distinct.

use super::admitted::PreludeField;
use super::*;
use talkbank_parser::generated_views::{
    LangcodeNode, SourceMember, TierBodyNode, UtteranceEndNode,
};

const ORDINARY: &str = include_str!("../../../../corpus/reference/content/prelude-controls.cha");
const CA: &str = include_str!("../../../../corpus/reference/content/prelude-ca-controls.cha");

#[derive(Clone, Copy)]
enum ControlKind {
    Ordinary,
    CA,
}

enum Edit {
    Identity,
    Word(&'static str, &'static str),
    Linker(&'static str, &'static str),
    Language(&'static str, &'static str),
}

#[derive(Clone, Copy)]
enum Expectation {
    Clean,
    Diagnostic(Verdict),
}

use talkbank_parser_tests::repo_paths::SpecExamplePath;

struct Case {
    example: SpecExamplePath,
    control: ControlKind,
    edit: Edit,
    expectation: Expectation,
}

impl Case {
    fn candidate<'a>(&self, control: &'a AdmittedControl) -> Candidate<'a> {
        match self.edit {
            Edit::Identity => Candidate::replace(control.prefix_edit(PrefixField::Tab), "\t"),
            Edit::Word(word, text) => Candidate::word(control, word, text),
            Edit::Linker(word, text) => {
                Candidate::replace(control.prelude_edit(word, PreludeField::Linker(0)), text)
            }
            Edit::Language(word, text) => {
                Candidate::replace(control.prelude_edit(word, PreludeField::LanguageCode), text)
            }
        }
    }
}

fn run_cases(cases: &[Case]) {
    let ordinary = AdmittedControl::parse(ORDINARY);
    let ca = AdmittedControl::parse(CA);
    let parser = TreeSitterParser::new().expect("parser");
    let mut failures = Vec::new();
    for case in cases {
        let control = match case.control {
            ControlKind::Ordinary => &ordinary,
            ControlKind::CA => &ca,
        };
        let candidate = case.candidate(control);
        let path = candidate.example(case.example);
        let before = failures.len();
        let file = match case.expectation {
            Expectation::Diagnostic(verdict) => observe(&candidate, verdict, &mut failures),
            Expectation::Clean => {
                let file = MainObservation::parse(&parser, &candidate.source);
                if !file.parse.diagnostics().is_empty() || !file.review.diagnostics().is_empty() {
                    failures.push(format!(
                        "{}: clean case diagnostics: {:?}",
                        case.example.name(),
                        (file.parse.diagnostics(), file.review.diagnostics())
                    ));
                }
                for expected in control.file().utterances() {
                    if expected.main.location.span().expect("located").start()
                        == candidate.original_tier.start
                    {
                        continue;
                    }
                    let range =
                        candidate.translated(expected.main.location.span().expect("located"));
                    if !file.utterances().any(|actual| {
                        actual.main.location.span().expect("located").start() == range.start
                            && actual.main.location.span().expect("located").end() == range.end
                            && expected.semantic_eq(actual)
                    }) {
                        failures.push(format!(
                            "{}: unchanged clean neighbor lost",
                            case.example.name()
                        ));
                    }
                }
                file
            }
        };
        check_retention(&candidate, &file, &mut failures);
        for input in [
            candidate
                .source
                .get(candidate.tier.clone())
                .expect("owned main tier"),
            candidate
                .source
                .get(candidate.tier.clone())
                .expect("owned main tier")
                .trim_end_matches('\n'),
        ] {
            assert_fragment_rebases(&path, input, |offset, errors| {
                ChatParser::parse_main_tier(&parser, input, offset, errors)
            });
            let errors = ErrorCollector::new();
            let outcome = ChatParser::parse_main_tier(&parser, input, 0, &errors);
            match case.expectation {
                Expectation::Diagnostic(Verdict::Parse(code) | Verdict::ParseInTier(code)) => {
                    if !matches!(outcome, ParseOutcome::Rejected) || errors.is_empty() {
                        failures.push(format!(
                            "{}: lowering/recovery accepted as a fragment",
                            case.example.name()
                        ));
                    }
                    // A healthy misplaced-linker CST reaches semantic lowering in both APIs.
                    // Native recovery instead rejects before that deep classifier.
                    if code == "E766" && !errors.to_vec().iter().any(|e| e.code.as_str() == code) {
                        failures.push(format!(
                            "{}: fragment lost typed linker diagnostic",
                            case.example.name()
                        ));
                    }
                }
                Expectation::Clean
                | Expectation::Diagnostic(Verdict::Validation(_) | Verdict::ValidationInTier(_)) => {
                    if !matches!(outcome, ParseOutcome::Parsed(_)) || !errors.is_empty() {
                        failures.push(format!(
                            "{}: a file-context policy became fragment rejection",
                            case.example.name()
                        ));
                    }
                }
            }
        }
        for failure in &mut failures[before..] {
            *failure = format!("{}: {failure}", case.example.name());
        }
    }
    assert!(
        failures.is_empty(),
        "complete prelude inventory:\n{}",
        failures.join("\n")
    );
}

trait MainSource {
    fn document(&self) -> talkbank_model::ChatFileRef<'_>;
    fn parsed_source(&self) -> &talkbank_parser::generated_views::ParsedSource<'_>;
}

impl MainSource for AdmittedControl {
    fn document(&self) -> talkbank_model::ChatFileRef<'_> {
        talkbank_model::ChatFileRef::from(self.file())
    }
    fn parsed_source(&self) -> &talkbank_parser::generated_views::ParsedSource<'_> {
        AdmittedControl::parsed_source(self)
    }
}

impl MainSource for MainObservation<'_> {
    fn document(&self) -> talkbank_model::ChatFileRef<'_> {
        talkbank_model::ChatFileRef::from(self.review.document())
    }
    fn parsed_source(&self) -> &talkbank_parser::generated_views::ParsedSource<'_> {
        &self.native
    }
}

fn check_retention(
    candidate: &Candidate<'_>,
    observed: &impl MainSource,
    failures: &mut Vec<String>,
) {
    let root = observed.parsed_source().root().expect("source owner");
    let file = observed.document();
    let expected = &candidate
        .control
        .file()
        .utterances()
        .find(|utterance| {
            utterance.main.location.span().expect("located").start()
                == candidate.original_tier.start
        })
        .expect("admitted target")
        .main;
    let Some(actual) = file
        .utterances()
        .find(|utterance| {
            utterance.main.location.span().expect("located").start() == candidate.tier.start
        })
        .map(|utterance| &utterance.main)
    else {
        failures.push("source-owned target main tier lost".to_owned());
        return;
    };
    let mut main = None;
    let mut body = None;
    let mut ending = None;
    let mut tokens = Vec::new();
    let mut recovery_ranges = Vec::new();
    for node in root.descendants() {
        let node = node.expect("native source bounds");
        let raw = node.raw_node();
        if raw.start_byte() < candidate.tier.start || candidate.tier.end < raw.end_byte() {
            continue;
        }
        if raw.is_error() {
            recovery_ranges.push(raw.byte_range());
        }
        if let Some(value) = node.typed::<MainTierNode>() {
            main = Some(value);
        }
        if let Some(value) = node.typed::<TierBodyNode>() {
            body = Some(value);
        }
        if let Some(value) = node.typed::<UtteranceEndNode>() {
            ending = Some(value);
        }
        if let Some(value) = node.typed::<LangcodeNode>() {
            tokens.push(value);
        }
    }
    if main.is_none() {
        failures.push("native target main-tier carrier lost".to_owned());
    }
    let Some(body) = body else {
        failures.push("native prelude lost its body carrier".to_owned());
        return;
    };
    let mut cursor = body.raw_node().walk();
    let view = talkbank_parser::generated_views::tier_body::SourceView::of(body, &mut cursor)
        .expect("body placement");
    if let Some(group) = view.body().language_code()
        && let SourceMember::Present(token) = group.langcode()
    {
        let range = token.raw_node().byte_range();
        if actual
            .content
            .language_code
            .as_ref()
            .and_then(|precode| precode.location.span())
            .map(|span| span.to_range())
            != Some(range.clone())
        {
            failures.push(format!(
                "positioned language token lost its span: {range:?}"
            ));
        }
        if !token.raw_node().has_error() {
            let spelling = candidate.source.get(range).expect("native language source");
            if !actual
                .content
                .language_code
                .as_ref()
                .is_some_and(|precode| spelling == format!("[- {}]", precode.code.as_str()))
            {
                failures.push("healthy positioned language token lost its decoded code".to_owned());
            }
        }
    }
    if let Some(span) = actual
        .content
        .language_code
        .as_ref()
        .and_then(|precode| precode.location.span())
    {
        if !tokens
            .iter()
            .any(|token| token.raw_node().byte_range() == (span.start()..span.end()))
        {
            failures.push("model language span has no source-owned native token".to_owned());
        }
    } else if actual.content.language_code.is_some() {
        failures.push("decoded language has no token provenance".to_owned());
    }
    let Some(ending) = ending else {
        failures.push("native prelude lost its ending carrier".to_owned());
        return;
    };
    if ending.raw_node().has_error() {
        failures.push("this closed-prelude deck tainted its original healthy ending".to_owned());
    } else if !expected.content.ending.semantic_eq(&actual.content.ending)
        || !expected.content.bullet.semantic_eq(&actual.content.bullet)
    {
        failures.push("healthy ending payload changed during prelude lowering".to_owned());
    }
    let positioned_linkers = matches!(
        view.body().linkers(),
        SourceMember::Present(group) if !group.raw_node().has_error()
    );
    if positioned_linkers {
        if actual.content.linkers.len() != expected.content.linkers.len() {
            failures.push("initial linker multiplicity changed during prelude lowering".to_owned());
        }
        for (original, token) in expected.content.linkers.iter().zip(&actual.content.linkers) {
            let original_range = original.location.span().expect("located").start()
                ..original.location.span().expect("located").end();
            let retained_range = if original_range == candidate.edit {
                candidate.edit.start..candidate.edit.start + candidate.replacement_len
            } else {
                candidate.translated(original.location.span().expect("located"))
            };
            let range = token.location.span().expect("located").start()
                ..token.location.span().expect("located").end();
            if range != retained_range
                || candidate.source.get(range) != Some(token.to_string().as_str())
            {
                failures.push("initial linker identity/order escaped its source owner".to_owned());
            }
        }
    } else {
        if !actual.content.linkers.is_empty() {
            failures.push("recovery was invented as positioned initial linkers".to_owned());
        }
        // These malformed-precode cases move original linkers under a native ERROR.
        // A non-Present slot is not evidence that the source contained no linkers.
        for original in &expected.content.linkers {
            let range = candidate.translated(original.location.span().expect("located"));
            if !recovery_ranges
                .iter()
                .any(|error| error.start <= range.start && range.end <= error.end)
            {
                failures
                    .push("unpositioned initial linker has no native recovery owner".to_owned());
            }
        }
    }
    let mut actual_words = Vec::new();
    walk_words(&actual.content.content, None, &mut |item| match item {
        WordItem::Word(word) => actual_words.push(word.to_chat_string()),
        WordItem::ReplacedWord(word) => actual_words.push(word.word.to_chat_string()),
        WordItem::Separator(_) => {}
    });
    let mut cursor = actual_words.iter();
    walk_words(&expected.content.content, None, &mut |item| {
        let word = match item {
            WordItem::Word(word) => word,
            WordItem::ReplacedWord(word) => &word.word,
            WordItem::Separator(_) => return,
        };
        if !cursor.any(|actual| *actual == word.to_chat_string()) {
            // A word inside a native recovery region was absorbed by it, not
            // silently dropped: the model keeps those bytes as unreadable.
            let range = candidate.translated(word.location.span().expect("located"));
            if recovery_ranges
                .iter()
                .any(|error| error.start <= range.start && range.end <= error.end)
            {
                return;
            }
            failures.push(format!(
                "healthy spoken word lost or reordered: {}",
                word.to_chat_string()
            ));
        }
    });
}

// Test concurrency talkbank-parser-tests-prelude-integration-corpus-isolation: independent
// parsers/collectors/models; no external mutable resource.

// Test state talkbank-parser-tests-prelude-integration-corpus-state: compiled-in canonical
// control/spec inputs; admitted controls and candidates are local immutable owners.

/// Guards: linker and language edits retain exact owner source bytes and enclosing tier
/// Kind: boundary
/// Not a type: AdmittedControl lends source-bound prelude edit capabilities; Candidate binds the
///   exact edit/owner, and closed control/expectation enums separate CA/ordinary and
///   parse/validation findings. Actual parsed prelude ranges must identify the requested authored
///   field.
/// State: [talkbank-parser-tests-prelude-integration-corpus-state]
/// Concurrency: [talkbank-parser-tests-prelude-integration-corpus-isolation]
#[test]
fn admitted_controls_issue_complete_prelude_edit_capabilities() {
    for source in [ORDINARY, CA] {
        let control = AdmittedControl::parse(source);
        for (word, field, spelling) in [
            ("bamboo", PreludeField::Linker(0), "+<"),
            ("bamboo", PreludeField::Linker(1), "+^"),
            ("bamboo", PreludeField::LanguageCode, "[- zho]"),
            ("birch", PreludeField::LanguageCode, "[- eng]"),
            ("cedar", PreludeField::LanguageCode, "[- zho]"),
        ] {
            let (owner, range, tier) = control.prelude_edit(word, field).into_parts();
            assert!(std::ptr::eq(owner, &control));
            assert_eq!(owner.source().get(range.clone()), Some(spelling));
            assert!(tier.start <= range.start && range.end <= tier.end);
        }
    }
}

/// Guards: identity word edits preserve canonical prelude order language and ending
/// Kind: contract
/// Not a type: AdmittedControl lends source-bound prelude edit capabilities; Candidate binds the
///   exact edit/owner, and closed control/expectation enums separate CA/ordinary and
///   parse/validation findings. Model/fragment projection semantics must retain surrounding source
///   facts.
/// State: [talkbank-parser-tests-prelude-integration-corpus-state]
/// Concurrency: [talkbank-parser-tests-prelude-integration-corpus-isolation]
#[test]
fn canonical_preludes_preserve_order_language_and_ending_provenance() {
    for source in [ORDINARY, CA] {
        let control = AdmittedControl::parse(source);
        for word in ["bamboo", "birch", "cedar", "fern"] {
            let spelling = control.word(word).to_chat_string();
            let candidate = Candidate::word(&control, word, &spelling);
            let mut failures = Vec::new();
            check_retention(&candidate, &control, &mut failures);
            assert!(failures.is_empty(), "{word}: {failures:?}");
        }
    }
}

/// Guards: E766 edits retain prelude and neighboring words across CA modes
/// Kind: contract
/// Not a type: AdmittedControl lends source-bound prelude edit capabilities; Candidate binds the
///   exact edit/owner, and closed control/expectation enums separate CA/ordinary and
///   parse/validation findings. Actual insertion position must produce the named linker finding
///   without losing other fields.
/// State: [talkbank-parser-tests-prelude-integration-corpus-state]
/// Concurrency: [talkbank-parser-tests-prelude-integration-corpus-isolation]
#[test]
fn misplaced_linker_specs_retain_prelude_and_surrounding_words() {
    run_cases(&[
        Case {
            example: SpecExamplePath::new("rules/E766/initial-linkers-control.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Identity,
            expectation: Expectation::Clean,
        },
        Case {
            example: SpecExamplePath::new("rules/E766/linker-after-bamboo.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Word("bamboo", "bamboo +<"),
            expectation: Expectation::Diagnostic(Verdict::Parse("E766")),
        },
        Case {
            example: SpecExamplePath::new("rules/E766/linker-after-birch.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Word("birch", "birch +<"),
            expectation: Expectation::Diagnostic(Verdict::Parse("E766")),
        },
        Case {
            example: SpecExamplePath::new("rules/E766/linker-after-cedar.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Word("cedar", "cedar +<"),
            expectation: Expectation::Diagnostic(Verdict::Parse("E766")),
        },
        Case {
            example: SpecExamplePath::new("rules/E766/linker-after-fern.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Word("fern", "fern +<"),
            expectation: Expectation::Diagnostic(Verdict::Parse("E766")),
        },
        Case {
            example: SpecExamplePath::new("rules/E766/linker-after-the-precode.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Language("bamboo", "[- zho] +<"),
            expectation: Expectation::Diagnostic(Verdict::Parse("E766")),
        },
        Case {
            example: SpecExamplePath::new("rules/E766/changed-initial-linker-control.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Linker("bamboo", "+^"),
            expectation: Expectation::Clean,
        },
        Case {
            example: SpecExamplePath::new("rules/E766/ca-initial-linkers-control.cha"),
            control: ControlKind::CA,
            edit: Edit::Identity,
            expectation: Expectation::Clean,
        },
        Case {
            example: SpecExamplePath::new("rules/E766/ca-linker-after-bamboo.cha"),
            control: ControlKind::CA,
            edit: Edit::Word("bamboo", "bamboo +<"),
            expectation: Expectation::Diagnostic(Verdict::Parse("E766")),
        },
        Case {
            example: SpecExamplePath::new("rules/E766/ca-linker-after-birch.cha"),
            control: ControlKind::CA,
            edit: Edit::Word("birch", "birch +<"),
            expectation: Expectation::Diagnostic(Verdict::Parse("E766")),
        },
        Case {
            example: SpecExamplePath::new("rules/E766/ca-linker-after-cedar.cha"),
            control: ControlKind::CA,
            edit: Edit::Word("cedar", "cedar +<"),
            expectation: Expectation::Diagnostic(Verdict::Parse("E766")),
        },
        Case {
            example: SpecExamplePath::new("rules/E766/ca-linker-after-fern.cha"),
            control: ControlKind::CA,
            edit: Edit::Word("fern", "fern +<"),
            expectation: Expectation::Diagnostic(Verdict::Parse("E766")),
        },
        Case {
            example: SpecExamplePath::new("rules/E766/ca-linker-after-the-precode.cha"),
            control: ControlKind::CA,
            edit: Edit::Language("bamboo", "[- zho] +<"),
            expectation: Expectation::Diagnostic(Verdict::Parse("E766")),
        },
        Case {
            example: SpecExamplePath::new("rules/E766/ca-changed-initial-linker-control.cha"),
            control: ControlKind::CA,
            edit: Edit::Linker("bamboo", "+^"),
            expectation: Expectation::Clean,
        },
    ]);
}

/// Guards: language changes select E755 without corrupting precode or ending identity
/// Kind: policy
/// Not a type: AdmittedControl lends source-bound prelude edit capabilities; Candidate binds the
///   exact edit/owner, and closed control/expectation enums separate CA/ordinary and
///   parse/validation findings. Individually admissible language codes can disagree with source
///   declarations.
/// State: [talkbank-parser-tests-prelude-integration-corpus-state]
/// Concurrency: [talkbank-parser-tests-prelude-integration-corpus-isolation]
#[test]
fn language_declaration_specs_keep_precode_and_ending_identity() {
    run_cases(&[
        Case {
            example: SpecExamplePath::new("rules/E755/declared-precodes-control.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Identity,
            expectation: Expectation::Clean,
        },
        Case {
            example: SpecExamplePath::new("rules/E755/undeclared-before-bamboo.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Language("bamboo", "[- fra]"),
            expectation: Expectation::Diagnostic(Verdict::ValidationInTier("E755")),
        },
        Case {
            example: SpecExamplePath::new("rules/E755/declared-change-before-bamboo-control.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Language("bamboo", "[- eng]"),
            expectation: Expectation::Clean,
        },
        Case {
            example: SpecExamplePath::new("rules/E755/undeclared-before-birch.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Language("birch", "[- fra]"),
            expectation: Expectation::Diagnostic(Verdict::ValidationInTier("E755")),
        },
        Case {
            example: SpecExamplePath::new("rules/E755/declared-change-before-birch-control.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Language("birch", "[- zho]"),
            expectation: Expectation::Clean,
        },
        Case {
            example: SpecExamplePath::new("rules/E755/undeclared-before-cedar.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Language("cedar", "[- fra]"),
            expectation: Expectation::Diagnostic(Verdict::ValidationInTier("E755")),
        },
        Case {
            example: SpecExamplePath::new("rules/E755/declared-change-before-cedar-control.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Language("cedar", "[- eng]"),
            expectation: Expectation::Clean,
        },
        Case {
            example: SpecExamplePath::new("rules/E755/ca-declared-precodes-control.cha"),
            control: ControlKind::CA,
            edit: Edit::Identity,
            expectation: Expectation::Clean,
        },
        Case {
            example: SpecExamplePath::new("rules/E755/ca-undeclared-before-bamboo.cha"),
            control: ControlKind::CA,
            edit: Edit::Language("bamboo", "[- fra]"),
            expectation: Expectation::Diagnostic(Verdict::ValidationInTier("E755")),
        },
        Case {
            example: SpecExamplePath::new(
                "rules/E755/ca-declared-change-before-bamboo-control.cha",
            ),
            control: ControlKind::CA,
            edit: Edit::Language("bamboo", "[- eng]"),
            expectation: Expectation::Clean,
        },
        Case {
            example: SpecExamplePath::new("rules/E755/ca-undeclared-before-birch.cha"),
            control: ControlKind::CA,
            edit: Edit::Language("birch", "[- fra]"),
            expectation: Expectation::Diagnostic(Verdict::ValidationInTier("E755")),
        },
        Case {
            example: SpecExamplePath::new("rules/E755/ca-declared-change-before-birch-control.cha"),
            control: ControlKind::CA,
            edit: Edit::Language("birch", "[- zho]"),
            expectation: Expectation::Clean,
        },
        Case {
            example: SpecExamplePath::new("rules/E755/ca-undeclared-before-cedar.cha"),
            control: ControlKind::CA,
            edit: Edit::Language("cedar", "[- fra]"),
            expectation: Expectation::Diagnostic(Verdict::ValidationInTier("E755")),
        },
        Case {
            example: SpecExamplePath::new("rules/E755/ca-declared-change-before-cedar-control.cha"),
            control: ControlKind::CA,
            edit: Edit::Language("cedar", "[- eng]"),
            expectation: Expectation::Clean,
        },
    ]);
}

/// Guards: malformed precode keeps native recovery evidence and fragment rejection
/// Kind: boundary
/// Not a type: AdmittedControl lends source-bound prelude edit capabilities; Candidate binds the
///   exact edit/owner, and closed control/expectation enums separate CA/ordinary and
///   parse/validation findings. Adversarial source bytes must cross the real native grammar
///   boundary.
/// State: [talkbank-parser-tests-prelude-integration-corpus-state]
/// Concurrency: [talkbank-parser-tests-prelude-integration-corpus-isolation]
#[test]
fn malformed_precode_specs_preserve_native_recovery_and_fragment_refusal() {
    run_cases(&[
        Case {
            example: SpecExamplePath::new("rules/E316/ordinary-healthy-structured-precode.cha"),
            control: ControlKind::Ordinary,
            edit: Edit::Identity,
            expectation: Expectation::Clean,
        },
        Case {
            example: SpecExamplePath::new(
                "rules/E316/ordinary-malformed-or-hostless-precode-position.cha",
            ),
            control: ControlKind::Ordinary,
            edit: Edit::Language("bamboo", "[- ]"),
            expectation: Expectation::Diagnostic(Verdict::ParseInTier("E316")),
        },
        Case {
            example: SpecExamplePath::new(
                "rules/E316/ordinary-malformed-or-hostless-precode-position-zho.cha",
            ),
            control: ControlKind::Ordinary,
            edit: Edit::Language("bamboo", "[- ZHO]"),
            expectation: Expectation::Diagnostic(Verdict::ParseInTier("E316")),
        },
        Case {
            example: SpecExamplePath::new(
                "rules/E316/ordinary-malformed-or-hostless-precode-position-z-ho.cha",
            ),
            control: ControlKind::Ordinary,
            edit: Edit::Language("bamboo", "[- z ho]"),
            expectation: Expectation::Diagnostic(Verdict::ParseInTier("E316")),
        },
        Case {
            example: SpecExamplePath::new(
                "rules/E316/ordinary-malformed-or-hostless-precode-position-137.cha",
            ),
            control: ControlKind::Ordinary,
            edit: Edit::Language("bamboo", "[/]"),
            expectation: Expectation::Diagnostic(Verdict::ParseInTier("E759")),
        },
        Case {
            example: SpecExamplePath::new("rules/E316/ca-healthy-structured-precode.cha"),
            control: ControlKind::CA,
            edit: Edit::Identity,
            expectation: Expectation::Clean,
        },
        Case {
            example: SpecExamplePath::new(
                "rules/E316/ca-malformed-or-hostless-precode-position.cha",
            ),
            control: ControlKind::CA,
            edit: Edit::Language("bamboo", "[- ]"),
            expectation: Expectation::Diagnostic(Verdict::ParseInTier("E316")),
        },
        Case {
            example: SpecExamplePath::new(
                "rules/E316/ca-malformed-or-hostless-precode-position-zho.cha",
            ),
            control: ControlKind::CA,
            edit: Edit::Language("bamboo", "[- ZHO]"),
            expectation: Expectation::Diagnostic(Verdict::ParseInTier("E316")),
        },
        Case {
            example: SpecExamplePath::new(
                "rules/E316/ca-malformed-or-hostless-precode-position-z-ho.cha",
            ),
            control: ControlKind::CA,
            edit: Edit::Language("bamboo", "[- z ho]"),
            expectation: Expectation::Diagnostic(Verdict::ParseInTier("E316")),
        },
        Case {
            example: SpecExamplePath::new(
                "rules/E316/ca-malformed-or-hostless-precode-position-142.cha",
            ),
            control: ControlKind::CA,
            edit: Edit::Language("bamboo", "[/]"),
            expectation: Expectation::Diagnostic(Verdict::ParseInTier("E759")),
        },
    ]);
}
