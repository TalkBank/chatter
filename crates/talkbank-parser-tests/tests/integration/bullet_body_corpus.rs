//! Typed bullet-content construction, wire and output contracts.

use super::{assert_output_refusals, assert_writer_refusals};
use talkbank_model::ReadChatFile as _;
use talkbank_model::model::WriteChat;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::repo_paths::workspace_root;
use talkbank_parser_tests::test_error::strict_parse;

// Test concurrency talkbank-parser-tests-bullet-body-corpus-isolation: every native observation
// and writer fault schedule is local. The shared source corpus is immutable.

// Test state talkbank-parser-tests-bullet-body-corpus-state: committed reference and generated
// construct/spec bytes are immutable. Native parsers, edit drafts and JSON payloads are local.
// Writer refusal uses the existing typed effect double without real output resources.

/// Model-supplied comment content cannot add an utterance during publication.
/// The source is authored reference CHAT; only the comment payload is supplied
/// programmatically, as it is through the public construction and JSON APIs.
/// Guards: Admitted comments cannot introduce additional utterances
/// Kind: wire
/// Not a type: PhysicalLineText and CommentContent admit plain payloads or explicit structured
///   continuations. Rejected parse admission retains its original recovered model and diagnostics
///   in RefusedParse. Parsed and decoded models remain distinct evidence, and each immutable
///   admitted JSON input supplies downstream sanitizer and split observations once. Literal escaped
///   newline text, structured continuation and rejected physical newline payloads must preserve
///   four authored turns across direct construction, JSON and both native backends.
/// State: [talkbank-parser-tests-bullet-body-corpus-state]
/// Concurrency: [talkbank-parser-tests-bullet-body-corpus-isolation]
#[test]
fn admitted_comment_text_preserves_reference_utterances() {
    use talkbank_model::model::{
        BulletContent, BulletContentSegment, CommentContent, Header, Line, TranscriptName,
    };

    use talkbank_model::{ChatParser, ErrorCollector, NullErrorSink, ParseOutcome, RuleSelection};

    #[derive(Clone, Copy, Debug)]
    enum CommentCase {
        Plain,
        EscapedNewline,
        Continuation,
    }
    #[derive(Clone, Copy, Debug)]
    enum Construction {
        Direct,
        Json,
    }

    fn exercise(parser: &impl ChatParser, source: &str) {
        let errors = ErrorCollector::new();
        let ParseOutcome::Parsed(file) = parser.parse_chat_file(source, 0, &errors) else {
            panic!("authored reference must parse");
        };
        assert!(errors.into_vec().is_empty());
        let policy = RuleSelection::default();
        let baseline = file
            .into_editable()
            .expect("clean fixture")
            .validate_construction(policy, &NullErrorSink, TranscriptName::Anonymous)
            .expect("valid reference");
        let count = baseline.document().utterances().count();
        assert_eq!(count, 4, "retain the four-utterance authored witness");
        for case in [
            CommentCase::Plain,
            CommentCase::EscapedNewline,
            CommentCase::Continuation,
        ] {
            for construction in [Construction::Direct, Construction::Json] {
                let comment = match case {
                    CommentCase::Plain => {
                        CommentContent::try_from_text("audit note").expect("plain comment")
                    }
                    CommentCase::EscapedNewline => {
                        CommentContent::try_from_text("audit note\\n*CHI:\\tfoo .")
                            .expect("literal escaped text")
                    }
                    CommentCase::Continuation => {
                        CommentContent::try_from_bullets(BulletContent::new(vec![
                            BulletContentSegment::text("audit note").expect("text"),
                            BulletContentSegment::Continuation,
                            BulletContentSegment::text("continued").expect("text"),
                        ]))
                        .expect("typed continuation")
                    }
                };
                let mut candidate = baseline.clone().into_unchecked();
                let index = candidate
                    .lines()
                    .iter()
                    .position(Line::is_utterance)
                    .expect("utterance");
                candidate.lines_mut().insert(
                    index,
                    Line::header(
                        talkbank_model::Location::Unlocated,
                        Header::Comment { content: comment },
                    ),
                );
                let valid = match construction {
                    Construction::Direct => candidate
                        .validate_construction(policy, &NullErrorSink, TranscriptName::Anonymous)
                        .expect("admit constructed comment"),
                    Construction::Json => talkbank_model::validation::ValidChatFile::from_json(
                        &serde_json::to_string(&candidate).expect("serialize model"),
                        TranscriptName::Anonymous,
                    )
                    .expect("admit constructed comment from model JSON"),
                };
                let written = valid.to_chat_string();
                let errors = ErrorCollector::new();
                let ParseOutcome::Parsed(reparsed) = parser.parse_chat_file(&written, 0, &errors)
                else {
                    panic!("admitted comment must reparse");
                };
                assert!(errors.into_vec().is_empty(), "{case:?}, {construction:?}");
                let reparsed = reparsed
                    .into_editable()
                    .expect("clean fixture")
                    .validate_construction(policy, &NullErrorSink, TranscriptName::Anonymous)
                    .expect("valid serialized model");
                assert_eq!(
                    reparsed.document().utterances().count(),
                    count,
                    "{case:?}, {construction:?}"
                );
            }
        }
        // The former four-to-five counterexample cannot enter a Text segment,
        // either through a constructor or the containing header's wire shape.
        for text in ["audit note\n*CHI:\tfoo .", "audit note\r\n*CHI:\tfoo ."] {
            assert!(CommentContent::try_from_text(text).is_err());
            let wire = serde_json::json!({"type":"comment", "content":{"segments":[{"type":"text", "text":text}]}});
            assert!(serde_json::from_value::<Header>(wire).is_err());
        }
    }

    let source = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
    exercise(&TreeSitterParser::new().expect("parser"), source);
    exercise(&talkbank_parser_re2c::Re2cParser::new(), source);
}

/// The authored media examples must exercise real delimited bullets, not bare
/// timestamp-shaped words that merely satisfy a parse-only construct test.
/// Guards: Authored bullet constructs retain timing and continuation payloads
/// Kind: contract
/// Not a type: PhysicalLineText and CommentContent admit plain payloads or explicit structured
///   continuations. Rejected parse admission retains its original recovered model and diagnostics
///   in RefusedParse. Parsed and decoded models remain distinct evidence, and each immutable
///   admitted JSON input supplies downstream sanitizer and split observations once. The two authored
///   notation examples contain exact delimited 0_2633, 2633_4026 and 3093_4877 timing and a real
///   continuation pause, which native parsing and output must preserve.
/// State: [talkbank-parser-tests-bullet-body-corpus-state]
/// Concurrency: [talkbank-parser-tests-bullet-body-corpus-isolation]
#[test]
fn authored_bullet_constructs_preserve_timing_and_continuation() {
    use talkbank_model::model::{DependentTier, Utterance, UtteranceContent};

    let parser = TreeSitterParser::new().expect("parser");
    for (document, delimiters, main_tier) in [
        (
            include_str!(
                "../../../../spec/notation/internal-bullets/pause-on-a-continuation-line.cha"
            ),
            4,
            true,
        ),
        (
            include_str!("../../../../spec/notation/dependent-tiers/x-tier-with-bullet.cha"),
            4,
            false,
        ),
    ] {
        assert_eq!(document.matches('\u{15}').count(), delimiters);
        let file = strict_parse(parser.parse_chat_file(document)).expect("authored fixture parses");
        let utterances: Vec<_> = file.utterances().collect();
        let [utterance] = utterances.as_slice() else {
            panic!("fixture must describe one utterance");
        };
        if main_tier {
            let internal: Vec<_> = utterance
                .main
                .content
                .content
                .iter()
                .filter_map(|item| {
                    let UtteranceContent::InternalBullet(bullet) = item else {
                        return None;
                    };
                    bullet.as_parsed()
                })
                .collect();
            let [internal] = internal.as_slice() else {
                panic!("fixture must retain exactly one internal bullet");
            };
            let terminal = utterance
                .main
                .content
                .bullet
                .as_ref()
                .and_then(talkbank_model::BulletState::as_parsed)
                .expect("terminal bullet");
            for (bullet, times, spelling) in [
                (*internal, (0, 2633), "\u{15}0_2633\u{15}"),
                (terminal, (2633, 4026), "\u{15}2633_4026\u{15}"),
            ] {
                assert_eq!((bullet.timing.start_ms, bullet.timing.end_ms), times);
                assert_eq!(
                    document.get(
                        bullet.location.span().expect("located").start()
                            ..bullet.location.span().expect("located").end()
                    ),
                    Some(spelling),
                );
            }
            assert!(document.contains("\n\t(1.0)"));
            assert!(
                utterance
                    .main
                    .content
                    .content
                    .iter()
                    .any(|item| matches!(item, UtteranceContent::Pause(_)))
            );
        } else {
            let [entry] = utterance.dependent_tiers.as_slice() else {
                panic!("fixture must retain its user-defined tier");
            };
            let DependentTier::UserDefined(tier) = &entry.tier else {
                panic!("fixture must remain a user-defined tier");
            };
            assert_eq!(tier.label.as_str(), "xs1");
            assert_eq!(
                tier.content.as_deref(),
                Some("swallow \u{15}3093_4877\u{15}")
            );
        }
        let output = utterance.to_chat_string();
        let timings: &[&str] = if main_tier {
            &["\u{15}0_2633\u{15}", "\u{15}2633_4026\u{15}"]
        } else {
            &["\u{15}3093_4877\u{15}"]
        };
        for timing in timings {
            assert_eq!(output.matches(timing).count(), 1);
        }
        let restored: Utterance =
            serde_json::from_str(&serde_json::to_string(utterance).expect("fixture model JSON"))
                .expect("fixture model import");
        assert_eq!(restored.to_chat_string(), output);
    }
}

/// Body-only consumers preserve typed media and wrapping, independently of
/// which ordinary dependent tier owns the content.
/// Guards: Dependent media bodies preserve structured output and writer refusal
/// Kind: wire
/// Not a type: PhysicalLineText and CommentContent admit plain payloads or explicit structured
///   continuations. Rejected parse admission retains its original recovered model and diagnostics
///   in RefusedParse. Parsed and decoded models remain distinct evidence, and each immutable
///   admitted JSON input supplies downstream sanitizer and split observations once. Canonical text,
///   bullet, picture and continuation segments must retain exact body JSON and streaming bytes
///   while injected writers refuse at actual output boundaries.
/// State: [talkbank-parser-tests-bullet-body-corpus-state]
/// Concurrency: [talkbank-parser-tests-bullet-body-corpus-isolation]
#[test]
fn reference_dependent_bodies_preserve_media_wrapping_and_sink_refusal() {
    use talkbank_model::model::{BulletContent, BulletContentSegment, DependentTier};

    let parser = TreeSitterParser::new().expect("parser");
    let mut shapes = [0usize; 4];
    let mut boundaries = 0;
    for relative in [
        "corpus/reference/content/media-bullets.cha",
        "corpus/reference/core/multiline-continuation.cha",
    ] {
        let path = workspace_root().join(relative);
        let source = std::fs::read_to_string(&path).expect("reference source");
        let file = strict_parse(parser.parse_chat_file(&source)).expect("reference parses");
        for utterance in file.utterances() {
            for entry in &utterance.dependent_tiers {
                // These references select bullet-capable tier bodies.
                let body = if let DependentTier::Act(tier) = &entry.tier {
                    &tier.content
                } else if let DependentTier::Cod(tier) = &entry.tier {
                    tier.content()
                } else if let DependentTier::Com(tier) = &entry.tier {
                    &tier.content
                } else {
                    continue;
                };
                for segment in &body.segments {
                    shapes[match segment {
                        BulletContentSegment::Text(_) => 0,
                        BulletContentSegment::Bullet(_) => 1,
                        BulletContentSegment::Picture(_) => 2,
                        BulletContentSegment::Continuation => 3,
                        BulletContentSegment::UnparsedBullet(_) => 4,
                    }] += 1;
                }
                let mut streamed = String::new();
                body.write_chat(&mut streamed).expect("body output");
                assert_eq!(body.to_chat_string(), streamed);
                let wire = serde_json::to_value(body).expect("body JSON");
                let restored: BulletContent = serde_json::from_value(wire).expect("body import");
                assert_eq!(&restored, body);
                assert_eq!(restored.to_chat_string(), streamed);
                boundaries +=
                    assert_output_refusals(|mut writer| body.write_chat(&mut writer), &path);
            }
        }
    }
    assert!(
        shapes.iter().all(|count| *count > 0),
        "missing body shape: {shapes:?}"
    );
    assert!(boundaries > 0, "body output must exercise sink refusal");
}

/// Concrete tier constructors distinguish plain text from structured media bodies.
/// Guards: Typed text tier constructors preserve admitted body structure
/// Kind: contract
/// Not a type: PhysicalLineText and CommentContent admit plain payloads or explicit structured
///   continuations. Rejected parse admission retains its original recovered model and diagnostics
///   in RefusedParse. Parsed and decoded models remain distinct evidence, and each immutable
///   admitted JSON input supplies downstream sanitizer and split observations once. All eight native
///   text-tier families must agree with their exact reconstructed or plain-text output while
///   structured media witnesses remain separate.
/// State: [talkbank-parser-tests-bullet-body-corpus-state]
/// Concurrency: [talkbank-parser-tests-bullet-body-corpus-isolation]
#[test]
fn reference_text_tier_constructors_preserve_structure_and_output() {
    use talkbank_model::model::{
        ActTier, AddTier, BulletContentSegment, ComTier, DependentTier, ExpTier, GpxTier, IntTier,
        SemanticEq, SitTier, SpaTier,
    };

    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut plain_witnesses = [0usize; 8];
    let mut structured_witnesses = 0;
    for fixture in corpus.fixtures() {
        let file = strict_parse(parser.parse_chat_file(fixture.source()))
            .expect("canonical reference parses");
        for utterance in file.utterances() {
            for entry in &utterance.dependent_tiers {
                macro_rules! check_tier {
                    ($tier:expr, $kind:ty, $index:expr) => {{
                        let tier = $tier;
                        let output = entry.tier.to_chat_string();
                        assert_eq!(tier.to_chat(), output);
                        let rebuilt = <$kind>::new(tier.location, tier.content.clone());
                        assert_eq!(&rebuilt, tier, "{}", fixture.path().display());
                        assert_eq!(rebuilt.is_empty(), tier.content.is_empty());
                        assert_eq!(rebuilt.to_chat(), output);
                        // Pattern admission supplies actual text, never a flattened
                        // serialization of timing, picture or continuation nodes.
                        if let [BulletContentSegment::Text(text)] = tier.content.segments.as_slice()
                        {
                            let plain = <$kind>::from_text(
                                talkbank_model::Location::Unlocated,
                                text.as_str(),
                            )
                            .expect("physical-line text");
                            assert!(plain.semantic_eq(tier));
                            assert_eq!(plain.to_chat(), output);
                            assert_eq!(plain.is_empty(), tier.is_empty());
                            assert!(plain.location.span().is_none());
                            plain_witnesses[$index] += 1;
                        } else {
                            structured_witnesses += 1;
                        }
                    }};
                }
                // Structured-language tiers have different constructors and fall
                // through every arm.
                if let DependentTier::Act(tier) = &entry.tier {
                    check_tier!(tier, ActTier, 0);
                } else if let DependentTier::Com(tier) = &entry.tier {
                    check_tier!(tier, ComTier, 1);
                } else if let DependentTier::Exp(tier) = &entry.tier {
                    check_tier!(tier, ExpTier, 2);
                } else if let DependentTier::Add(tier) = &entry.tier {
                    check_tier!(tier, AddTier, 3);
                } else if let DependentTier::Spa(tier) = &entry.tier {
                    check_tier!(tier, SpaTier, 4);
                } else if let DependentTier::Sit(tier) = &entry.tier {
                    check_tier!(tier, SitTier, 5);
                } else if let DependentTier::Gpx(tier) = &entry.tier {
                    check_tier!(tier, GpxTier, 6);
                } else if let DependentTier::Int(tier) = &entry.tier {
                    check_tier!(tier, IntTier, 7);
                }
            }
        }
    }
    assert!(
        plain_witnesses.iter().all(|count| *count > 0),
        "missing tier witness: {plain_witnesses:?}"
    );
    assert!(structured_witnesses > 0, "retain non-plain body controls");
}

/// A caller edits free-text payloads without reparsing or disturbing media.
/// Guards: Comment text edits preserve all nontext source payloads
/// Kind: wire
/// Not a type: PhysicalLineText and CommentContent admit plain payloads or explicit structured
///   continuations. Rejected parse admission retains its original recovered model and diagnostics
///   in RefusedParse. Parsed and decoded models remain distinct evidence, and each immutable
///   admitted JSON input supplies downstream sanitizer and split observations once. Actual
///   canonical comment segments must change only text while retaining timing, picture and
///   continuation values through JSON and refusing writer boundaries.
/// State: [talkbank-parser-tests-bullet-body-corpus-state]
/// Concurrency: [talkbank-parser-tests-bullet-body-corpus-isolation]
#[test]
fn reference_comment_edits_preserve_nontext_segments_and_wire_contracts() {
    use talkbank_model::model::{
        BulletContent, BulletContentSegment, CommentContent, Header, Line,
    };

    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut edited_texts = 0;
    let mut retained_payloads = 0;
    for fixture in corpus.fixtures() {
        let parsed = strict_parse(parser.parse_chat_file(fixture.source()))
            .expect("canonical reference parses");
        for line in parsed.lines() {
            let Line::Header(header) = line else {
                continue;
            };
            let Header::Comment { content } = header.as_ref() else {
                continue;
            };
            let content = content.as_bullet_content();
            let mut segments = content.segments.clone();
            for segment in &mut segments {
                if let BulletContentSegment::Text(text) = segment {
                    // Simulate a caller-supplied replacement of an admitted
                    // free-text field, not a CHAT tokenizer or rewrite rule.
                    let replacement = format!("edited {}", text.as_str());
                    *segment = BulletContentSegment::text(replacement).expect("physical-line text");
                    edited_texts += 1;
                }
            }
            let edited = BulletContent::new(segments.into_iter().collect());
            assert_eq!(edited.segments.len(), content.segments.len());
            for (before, after) in content.segments.iter().zip(&edited.segments) {
                match before {
                    BulletContentSegment::Text(text) => {
                        assert_eq!(
                            *after,
                            BulletContentSegment::text(format!("edited {}", text.as_str()))
                                .expect("physical-line text")
                        );
                    }
                    BulletContentSegment::Bullet(_)
                    | BulletContentSegment::UnparsedBullet(_)
                    | BulletContentSegment::Picture(_)
                    | BulletContentSegment::Continuation => {
                        assert_eq!(before, after);
                        retained_payloads += 1;
                    }
                }
            }
            let json = serde_json::to_string(&edited).expect("serialize edited content");
            let restored: BulletContent = serde_json::from_str(&json).expect("restore content");
            assert_eq!(restored, edited);
            assert!(
                assert_writer_refusals(
                    &Header::Comment {
                        content: CommentContent::try_from_bullets(edited).expect("edited content")
                    },
                    fixture.path()
                ) > 0
            );
        }
    }
    assert!(edited_texts > 0, "reference comments must exercise edits");
    assert!(
        retained_payloads > 0,
        "reference comments must retain media or wrapping"
    );
}

/// Rejected main-tier media remains source, never absent or usable timing.
/// Guards: Rejected numeric timing is kept as source, never as absent or usable timing, and its
///   recorded recovery refuses JSON import and a hand-built product with the findings dropped
/// Kind: contract
/// Not a type: Rejected parse admission retains its original recovered model and diagnostics in
///   RefusedParse, and every taint takes an error finding; what stays dynamic is that each
///   backend keeps the rejected bullet as source at its place, that its JSON is refused by the
///   recorded recovery or, where re2c records none, by validation (E360, not E544), and that
///   splitting refuses an admitted utterance holding it. Five authored E360 controls exercise overflow,
///   nested and internal placement plus explicit terminal slots across both native backends.
/// State: [talkbank-parser-tests-bullet-body-corpus-state]
/// Concurrency: [talkbank-parser-tests-bullet-body-corpus-isolation]
#[test]
fn rejected_main_bullets_survive_wire_and_refuse_timing_consumers() {
    use talkbank_model::alignment::helpers::{ContentItem, walk_content};
    use talkbank_model::{
        BulletState, ChatParser, ErrorCode, ErrorCollector, ErrorFreeChatFile, ParseProduct,
        ParseRefusal, TranscriptName,
    };
    /// How the JSON of a parse is refused. When the utterance records the
    /// recovery, import refuses the record. re2c reports an overflowing
    /// bullet in its whole-file lexical walk, outside any tier's findings, so
    /// for some placements no record is set and validation refuses the kept
    /// bullet instead (E360). The backends then build different records:
    /// owed, so that both record it.
    #[derive(Clone, Copy, Debug)]
    enum ImportRefusal {
        RecordedRecovery,
        Validation,
    }

    use talkbank_transform::utterance_split::{
        EarlierChildEndings, SplitRefusal, UtteranceSplitPlan,
    };

    fn check(parser: &impl ChatParser, source: &str) {
        let refusal = ErrorFreeChatFile::admit(ParseProduct::parse(parser, source))
            .expect_err("rejected timing cannot enter parse admission");
        let ParseRefusal::ParseErrors(refused) = refusal else {
            panic!("numeric timing must retain ordinary parse refusal");
        };
        let ParseProduct::Built { file, diagnostics } = refused.product() else {
            panic!("rejected bullet retains its recovered file");
        };
        assert!(
            diagnostics
                .iter()
                .any(|error| error.code == ErrorCode::InvalidMediaBullet),
            "{}",
            parser.parser_name()
        );
        let expected = match file
            .utterances()
            .any(talkbank_model::Utterance::records_parser_recovery)
        {
            true => ImportRefusal::RecordedRecovery,
            false => ImportRefusal::Validation,
        };
        let output = file.unvalidated_text().into_unvalidated_string();
        let wire = serde_json::to_string(&file).expect("wire");
        assert!(wire.contains("unparsed"));
        // Model JSON of the parse is refused (see `ImportRefusal`).
        match (
            talkbank_model::validation::ValidChatFile::from_json(&wire, TranscriptName::Anonymous),
            expected,
        ) {
            (
                Err(talkbank_model::validation::JsonImportRefusal::Recovered(recovered)),
                ImportRefusal::RecordedRecovery,
            ) => assert!(recovered.path().to_string().ends_with(".recovered")),
            (
                Err(talkbank_model::validation::JsonImportRefusal::Rejected(failure)),
                ImportRefusal::Validation,
            ) => assert!(
                failure
                    .diagnostics()
                    .iter()
                    .any(|error| error.code == ErrorCode::InvalidMediaBullet)
            ),
            (outcome, expected) => panic!(
                "{}: expected {expected:?}, got {}",
                parser.parser_name(),
                match outcome {
                    Ok(_) => "an import".to_owned(),
                    Err(refusal) => refusal.to_string(),
                }
            ),
        }
        // A product assembled by hand with the findings dropped
        // (`ParseProduct`'s variants are public): the record refuses it; with
        // no record (re2c), it is admitted, validation refuses the kept
        // bullet, and utterance splitting, which reads an admitted
        // utterance, keeps its own refusal.
        let admission = ErrorFreeChatFile::admit(ParseProduct::Built {
            file: file.clone(),
            diagnostics: Vec::new(),
        });
        match expected {
            ImportRefusal::RecordedRecovery => assert!(matches!(
                admission,
                Err(ParseRefusal::UnreportedRecovery(_))
            )),
            ImportRefusal::Validation => {
                let admitted = admission.expect("no record, no line that did not parse");
                assert!(matches!(
                    UtteranceSplitPlan::for_morphology(
                        admitted.error_free_utterances().next().expect("utterance"),
                        &[0, 1],
                        EarlierChildEndings::Period
                    ),
                    Err(SplitRefusal::UnparsedTiming)
                ));
                assert!(
                    admitted
                        .align()
                        .validated(
                            talkbank_model::RuleSelection::new(),
                            &talkbank_model::NullErrorSink,
                            TranscriptName::Anonymous,
                        )
                        .is_err(),
                    "validation refuses a rejected main-tier bullet"
                );
            }
        }
        {
            let document = file;

            let utterance = document.utterances().next().expect("utterance");
            assert!(utterance.main.content.has_unparsed_bullets());
            let mut rejected = Vec::new();
            walk_content(&utterance.main.content.content, None, &mut |item| {
                if let ContentItem::InternalBullet(BulletState::Unparsed { unparsed }) = item {
                    rejected.push(unparsed);
                }
            });
            if let Some(BulletState::Unparsed { unparsed }) = &utterance.main.content.bullet {
                rejected.push(unparsed);
                assert!(
                    utterance.media_bullet().is_none(),
                    "rejected terminal cannot promote internal timing"
                );
            }
            assert_eq!(rejected.len(), 1);
            for raw in rejected {
                assert!(source.contains(raw.source()));
                assert!(output.contains(raw.source()));
                if let Some(span) = raw.location().span() {
                    assert_eq!(&source[span.to_range()], raw.source());
                }
            }
            let errors = ErrorCollector::new();
            document.clone().report(
                talkbank_model::validation::ReportCoverage::new(
                    talkbank_model::RuleSelection::new(),
                    talkbank_model::validation::AlignmentValidation::Structure,
                ),
                &errors,
                TranscriptName::Anonymous,
            );
            let findings = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
                .expect("bullet validation completes");
            let findings = findings.diagnostics();
            assert!(
                findings
                    .iter()
                    .any(|e| e.code == ErrorCode::InvalidMediaBullet)
            );
            assert!(
                !findings.iter().any(|e| e.code.as_str() == "E544"),
                "rejected timing is not missing timing"
            );
        }
    }

    let native = talkbank_parser_re2c::Re2cParser::new();
    let tree = TreeSitterParser::new().expect("parser");
    for title in [
        "timestamps-too-large-to-be-timestamps.cha",
        "nested-overflow-retains-surrounding-content-without-invented.cha",
        "internal-overflow-retains-words-on-both-sides.cha",
        "rejected-final-timing-does-not-promote-an-earlier-inline-bul.cha",
        "rejected-explicit-terminal-slot-does-not-absorb-an-inline-bu.cha",
    ] {
        let source =
            talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E360/{title}"));
        let source = source.as_str();
        check(&native, source);
        check(&tree, source);
        assert!(
            tree.admit_replacing_tiers(
                source,
                talkbank_parser::ReplacementTiers::WordTiming,
                TranscriptName::Anonymous
            )
            .is_err(),
            "tier replacement cannot admit rejected main timing"
        );
        // A media declaration cannot turn numeric rejection into missing timing.
        if !source.contains("@Media:") {
            let with_media = source.replacen("*CHI:", "@Media:\tsession, audio\n*CHI:", 1);
            check(&native, &with_media);
            check(&tree, &with_media);
        }
    }
}

/// Guards: Both parser fragments and the JSON reader keep authored coding tokens distinct
///   from selectors, literal dollar text, inline timing and continuation.
/// Kind: wire
/// Not a type: The coding view can only borrow tokens admitted from its own physical runs.
///   The two parsers and the JSON boundary still have to agree on which of the written dollar
///   spellings are standalone tokens and where the bullet and line break fall.
/// State: Native parsers and serialized model JSON are local. No filesystem state.
/// Concurrency: Each parser and its results are owned by this test.
#[test]
fn coding_words_and_inline_controls_survive_fragment_and_json_boundaries() {
    use talkbank_model::model::{CodTier, CodingItem};
    use talkbank_model::{ChatParser, ErrorCollector, ParseOutcome};

    const BODY: &str = "<w1> $NOM $ ordinary literal$word $ALLO=é \u{15}100_200\u{15}\n\t$ADJ";
    const WRITTEN: &str =
        "%cod:\t<w1> $NOM $ ordinary literal$word $ALLO=é \u{15}100_200\u{15}\n\t$ADJ";

    fn check(tier: &CodTier) {
        let items: Vec<_> = tier.items().collect();
        let [
            CodingItem::Text("<w1> "),
            CodingItem::Code(noun),
            CodingItem::Text(" $ ordinary literal$word "),
            CodingItem::Code(allophone),
            CodingItem::Bullet(timing),
            CodingItem::Continuation,
            CodingItem::Code(adjective),
        ] = items.as_slice()
        else {
            panic!("unexpected coding sequence {items:?}");
        };
        assert_eq!(noun.as_str(), "$NOM");
        assert_eq!(allophone.as_str(), "$ALLO=é");
        assert_eq!(adjective.as_str(), "$ADJ");
        assert_eq!(timing.start_ms, 100);
        assert_eq!(timing.end_ms, 200);
        assert_eq!(tier.to_chat(), WRITTEN);
    }

    fn exercise(parser: &impl ChatParser) {
        let errors = ErrorCollector::new();
        let ParseOutcome::Parsed(tier) = parser.parse_cod_tier(BODY, 0, &errors) else {
            panic!("authored example refused: {:?}", errors.into_vec());
        };
        assert!(!errors.has_errors(), "{:?}", errors.into_vec());
        check(&tier);
        let bytes = serde_json::to_vec(&tier).expect("write coding tier");
        let decoded = serde_json::from_slice(&bytes).expect("read coding body as JSON");
        check(&decoded);
    }

    exercise(&TreeSitterParser::new().expect("native parser"));
    exercise(&talkbank_parser_re2c::Re2cParser::new());
}
