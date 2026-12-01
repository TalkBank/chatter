//! Both parser backends record the same per-tier parse health for a damaged
//! text or custom tier, and that damage stays with the tier it is in.
//!
//! Parse health gates cross-tier alignment: a tainted domain's checks are
//! skipped. Until 0.35.0 the Tree-sitter backend tainted every alignment
//! domain when a tier with no domain of its own (`%com`, a `%x` tier, any
//! text tier) was damaged, so a malformed comment line withheld the `%mor`
//! and `%pho` alignment checks of its utterance, while the re2c backend ran
//! them. The domain a tier's damage belongs to is now one model-owned table
//! (`StandardDependentTierKind::health_tier`), in which those tiers have no
//! domain. The inputs are authored spec examples.
//!
//! The damaged line is reported alike too: each backend reports exactly one
//! E316, at the NAK that does not begin a media bullet, and leaves an
//! `UnreadableText` marker (the line's label and location, no body text) in
//! the tier's place.

use talkbank_model::model::{DependentTier, ParseHealthState, ParseHealthTier};
use talkbank_model::{ChatParser, ErrorCode, Span};
use talkbank_parser_tests::repo_paths::SpecExamplePath;
use talkbank_parser_tests::test_error::TestError;

/// Every domain a dependent tier's damage could be recorded in.
const DEPENDENT_DOMAINS: [ParseHealthTier; 10] = [
    ParseHealthTier::Mor,
    ParseHealthTier::Gra,
    ParseHealthTier::Pho,
    ParseHealthTier::Wor,
    ParseHealthTier::Mod,
    ParseHealthTier::Sin,
    ParseHealthTier::Modsyl,
    ParseHealthTier::Phosyl,
    ParseHealthTier::Phoaln,
    ParseHealthTier::Phoint,
];

/// One backend's reading of a source: the health of each utterance, the
/// unreadable-text markers, and every diagnostic code from parsing and then
/// validation.
struct Observation {
    health: Vec<ParseHealthState>,
    /// The codes parsing itself reported: the damage.
    parse_codes: Vec<ErrorCode>,
    /// Each marker's label and located span, in document order.
    markers: Vec<(String, Option<Span>)>,
    /// Every kept dependent tier's label, in document order.
    tier_kinds: Vec<String>,
    codes: Vec<ErrorCode>,
}

fn observe(parser: &impl ChatParser, source: &str) -> Observation {
    let captured = crate::source_capture::NativeCapture::observe(parser, source, 0);
    let parse_codes = captured
        .diagnostics()
        .iter()
        .map(|error| error.code)
        .collect();
    let reviewed = captured.review(talkbank_model::RuleSelection::new());
    let file = reviewed.document();
    Observation {
        parse_codes,
        markers: file
            .utterances()
            .flat_map(|utterance| &utterance.dependent_tiers)
            .filter_map(|entry| {
                let DependentTier::UnreadableText(marker) = &entry.tier else {
                    return None;
                };
                Some((marker.label().to_owned(), marker.location().span()))
            })
            .collect(),
        tier_kinds: file
            .utterances()
            .flat_map(|utterance| &utterance.dependent_tiers)
            .map(|entry| entry.kind().to_owned())
            .collect(),
        health: file
            .utterances()
            .map(|utterance| utterance.parse_health())
            .collect(),
        codes: reviewed.diagnostics().map(|error| error.code).collect(),
    }
}

/// A spec example whose only damage is in a text or custom tier, with the
/// alignment finding (if the example has one) that must still be reported.
struct Case {
    example: SpecExamplePath,
    title: &'static str,
    still_reported: Option<ErrorCode>,
}

const CASES: &[Case] = &[
    Case {
        example: SpecExamplePath::new(
            "rules/E316/malformed-media-syntax-in-com-text-is-marked-unreadable.cha",
        ),
        title: "Malformed media syntax in com text is marked unreadable",
        still_reported: None,
    },
    Case {
        example: SpecExamplePath::new(
            "rules/E316/malformed-media-syntax-in-xnote-text-is-marked-unreadable.cha",
        ),
        title: "Malformed media syntax in xnote text is marked unreadable",
        still_reported: None,
    },
    Case {
        example: SpecExamplePath::new(
            "rules/E316/malformed-media-syntax-in-com-text-leaves-morphology-alignme.cha",
        ),
        title: "Malformed media syntax in com text leaves morphology alignment judged",
        still_reported: Some(ErrorCode::MorCountMismatchTooFew),
    },
    Case {
        example: SpecExamplePath::new(
            "rules/E316/malformed-media-syntax-in-xmod-text-is-not-damage-to-model-p.cha",
        ),
        title: "Malformed media syntax in xmod text is not damage to model phonology",
        still_reported: Some(ErrorCode::ModCountMismatchTooFew),
    },
    // The same damage in three kinds of tier, each beside intact `%mor` and
    // `%gra` tiers in a three-utterance file: a bullet-text tier, a
    // plain-text tier and a custom tier.
    Case {
        example: SpecExamplePath::new(
            "rules/E330/a-comment-body-beginning-with-a-bare-bullet-opener.cha",
        ),
        title: "A comment body beginning with a bare bullet opener",
        still_reported: None,
    },
    Case {
        example: SpecExamplePath::new(
            "rules/E330/a-translation-body-beginning-with-a-bare-bullet-opener.cha",
        ),
        title: "A translation body beginning with a bare bullet opener",
        still_reported: None,
    },
    Case {
        example: SpecExamplePath::new(
            "rules/E330/a-user-defined-body-beginning-with-a-bare-bullet-opener.cha",
        ),
        title: "A user-defined body beginning with a bare bullet opener",
        still_reported: None,
    },
];

/// Guards: Damaged text and custom tiers retain local recovery while all alignment domains remain
///   available
/// Kind: contract
/// Not a type: NativeCapture admits intrinsic completion before consuming the actual model through
///   ModelReview. The immutable review keeps computed domain health and complete model findings
///   while parser diagnostic codes derive from the same original capture. Seven authored
///   specification bodies select exact E316 markers source spans preserved health and W111
///   shadow-label warnings through both native parsers. Typed domain tables cannot predict actual C
///   grammar recovery of damaged source.
/// State: [committed-files-read-only]
/// Concurrency: [fresh-source-reads]
#[test]
fn text_tier_damage_is_recorded_alike_and_taints_no_alignment_domain() -> Result<(), TestError> {
    let tree_sitter = talkbank_parser::TreeSitterParser::new()?;
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    for case in CASES {
        let title = case.title;
        let source = case.example.read();
        let primary = observe(&tree_sitter, &source);
        let native = observe(&re2c, &source);

        // The same health, utterance by utterance.
        assert_eq!(primary.health, native.health, "{title}");
        // The same one marker, by label.
        let labels = |observed: &Observation| {
            observed
                .markers
                .iter()
                .map(|(label, _)| label.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(labels(&primary), labels(&native), "{title}: markers");
        for (backend, observed) in [("tree-sitter", &primary), ("re2c", &native)] {
            // The damage was seen, once: this is not agreement about nothing.
            let unreadable = |codes: &[ErrorCode]| {
                codes
                    .iter()
                    .filter(|code| **code == ErrorCode::UnparsableContent)
                    .count()
            };
            assert_eq!(
                unreadable(&observed.parse_codes),
                1,
                "{backend} {title}: one E316 for the unreadable body: {:?}",
                observed.parse_codes
            );
            assert_eq!(
                unreadable(&observed.codes),
                1,
                "{backend} {title}: validation reported the body again: {:?}",
                observed.codes
            );
            assert!(
                !observed.codes.contains(&ErrorCode::TreeParsingError),
                "{backend} {title}: unreadable text is not a traversal error: {:?}",
                observed.codes
            );
            let [(label, span)] = observed.markers.as_slice() else {
                panic!("{backend} {title}: one marker: {:?}", observed.markers);
            };
            let span = span.expect("a parsed marker is located");
            assert!(
                source[span.start()..span.end()].starts_with(&format!("%{label}:")),
                "{backend} {title}: the marker is located at its tier line"
            );
            assert!(!observed.health.is_empty(), "{backend} {title}");
            for health in &observed.health {
                for domain in DEPENDENT_DOMAINS {
                    assert!(
                        !health.is_tier_tainted(domain),
                        "{backend} {title}: {domain:?} tainted by a tier no alignment reads"
                    );
                }
            }
            // No alignment was skipped, and the one that has a finding
            // reports it.
            assert!(
                !observed.codes.contains(&ErrorCode::TierValidationError),
                "{backend} {title}: an alignment was skipped: {:?}",
                observed.codes
            );
            if let Some(expected) = case.still_reported {
                assert!(
                    observed.codes.contains(&expected),
                    "{backend} {title}: missing {expected:?} in {:?}",
                    observed.codes
                );
            }
        }
        // W111 examines the label only: a custom label that shadows a
        // standard tier is warned about once by each backend, whether or
        // not the tier's body could be read, and never for another label.
        let warnings = |observed: &Observation| {
            observed
                .codes
                .iter()
                .filter(|code| **code == ErrorCode::CommentedStandardTier)
                .count()
        };
        assert_eq!(warnings(&primary), warnings(&native), "{title}: W111");
        assert_eq!(
            warnings(&primary),
            usize::from(title.contains("xmod")),
            "{title}: W111 follows the label"
        );
    }
    Ok(())
}

/// One utterance's health and every code its file reported, through `parser`,
/// from a one-speaker transcript built around `lines`.
fn observe_lines(parser: &impl ChatParser, lines: &str) -> (ParseHealthState, Observation) {
    let source = talkbank_parser_tests::from_source::SingleSpeaker::english(lines).source();
    let observed = observe(parser, &source);
    let [health] = observed.health.as_slice() else {
        panic!("one utterance in {lines:?}: {:?}", observed.health);
    };
    (*health, observed)
}

/// Guards: a damaged dependent tier the parser could not keep (Tree-sitter drops a `%tim` line
///   whose body holds a bare NAK, reporting E316 and E330) taints only its own domain, never the
///   main tier, so the main tier's own checks and its alignments still run: E705 for a `%mor`
///   one item short, E305 for a main tier with no terminator. Until the unheld record carried
///   its region, the funnel's sweep found the dropped line's errors in no kept tier and tainted
///   the main tier for them, which withheld both findings (E705 became the W600 skip).
/// Kind: contract
/// Not a type: the dropped tier's region is a value on the unheld record and placement is a closed
///   enum over it; which tiers a real parse drops, and which errors the sweep then finds inside
///   the dropped line, are the grammar's recovery and the backends' reports, seen only by parsing.
///   On Tree-sitter the test first pins the precondition: the `%tim` is absent from the model
///   and the utterance records the loss.
/// State: two in-memory transcripts built from authored lines, parsed by two fresh parsers.
/// Concurrency: none; the two parsers and both transcripts are owned by this test alone.
#[test]
fn a_damaged_tier_dropped_at_lowering_leaves_the_main_tier_judged() -> Result<(), TestError> {
    let tree_sitter = talkbank_parser::TreeSitterParser::new()?;
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    let short_mor = "*CHI:\thello world .\n%mor:\tn|hello .\n%tim:\t\u{15}_\u{15}";
    let unterminated = "*CHI:\thello world\n%tim:\t\u{15}_\u{15}";

    // Tree-sitter drops the damaged line: the case under test is reached.
    // The tier is gone from the model (no `%tim`, kept or as an unreadable
    // marker), and the utterance records its loss: the health is not clean
    // although the main tier and `%mor` are.
    let (dropped_health, dropped) = observe_lines(&tree_sitter, short_mor);
    assert!(dropped.parse_codes.contains(&ErrorCode::TreeParsingError));
    assert!(
        !dropped.tier_kinds.iter().any(|kind| kind == "tim")
            && !dropped.markers.iter().any(|(label, _)| label == "tim"),
        "the damaged %tim is dropped: {:?} {:?}",
        dropped.tier_kinds,
        dropped.markers
    );
    assert!(
        !dropped_health.is_clean(),
        "the dropped tier is recorded on the utterance: {dropped_health:?}"
    );

    for (backend, parser) in [
        ("tree-sitter", &tree_sitter as &dyn ChatParserObject),
        ("re2c", &re2c),
    ] {
        let (health, observed) = parser.observe_lines(short_mor);
        assert!(
            health.is_tier_clean(ParseHealthTier::Main)
                && health.is_tier_clean(ParseHealthTier::Mor),
            "{backend}: {health:?}"
        );
        assert!(
            observed.codes.contains(&ErrorCode::MorCountMismatchTooFew)
                && !observed.codes.contains(&ErrorCode::AlignmentNotChecked),
            "{backend}: the main-to-%mor alignment is judged: {:?}",
            observed.codes
        );
        let (health, observed) = parser.observe_lines(unterminated);
        assert!(
            health.is_tier_clean(ParseHealthTier::Main),
            "{backend}: {health:?}"
        );
        assert!(
            observed.codes.contains(&ErrorCode::MissingTerminator),
            "{backend}: the main tier's own check runs: {:?}",
            observed.codes
        );
    }
    Ok(())
}

/// Guards: a main-tier error beside a recovered `%mor` taints the main tier as well as `%mor`.
///   The control character in the main tier (E315) is reported by the lexical scan, before the
///   main tier lowers, so on Tree-sitter only the funnel's sweep records it; the sweep once
///   stopped at an utterance that recorded a recovery already (the `%mor` tier's own, E702) and
///   left the main tier clean beside the damage.
/// Kind: contract
/// Not a type: recording only joins, by construction of the record; that the sweep reaches an
///   utterance whose tier already recorded, and that the backends report these errors where they
///   do, is seen only by parsing.
/// State: one in-memory transcript built from authored lines, parsed by two fresh parsers.
/// Concurrency: none; the transcript and its two parsers are created and dropped inside the test.
#[test]
fn a_main_tier_error_beside_a_recovered_mor_taints_the_main_tier() -> Result<(), TestError> {
    let tree_sitter = talkbank_parser::TreeSitterParser::new()?;
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    let lines = "*CHI:\thello\u{7f} .\n%mor:\tn|hello |x .";
    for (backend, parser) in [
        ("tree-sitter", &tree_sitter as &dyn ChatParserObject),
        ("re2c", &re2c),
    ] {
        let (health, observed) = parser.observe_lines(lines);
        assert!(
            observed
                .parse_codes
                .contains(&ErrorCode::InvalidControlCharacter)
                && observed
                    .parse_codes
                    .contains(&ErrorCode::InvalidMorphologyFormat),
            "{backend}: both errors reported: {:?}",
            observed.parse_codes
        );
        assert!(
            health.is_tier_tainted(ParseHealthTier::Main)
                && health.is_tier_tainted(ParseHealthTier::Mor),
            "{backend}: {health:?}"
        );
    }
    Ok(())
}

/// [`observe_lines`] behind a trait object, so both backends run in one loop.
trait ChatParserObject {
    fn observe_lines(&self, lines: &str) -> (ParseHealthState, Observation);
}

impl<P: ChatParser> ChatParserObject for P {
    fn observe_lines(&self, lines: &str) -> (ParseHealthState, Observation) {
        observe_lines(self, lines)
    }
}
