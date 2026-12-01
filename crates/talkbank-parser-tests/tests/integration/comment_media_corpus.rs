//! Authored mixed-media comments retain their parsed order through admission.

#![allow(clippy::expect_used)]

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{BulletContentSegment, Header, TranscriptName};
use talkbank_model::{ErrorCollector, WriteChat};
use talkbank_parser::TreeSitterParser;
use talkbank_transform::parse_source_with_parser;

const SOURCE: &str = include_str!("../../../../corpus/reference/tiers/comment-media-segments.cha");

/// Guards: Borrowed to owned source admission retains mixed comment media ordering and actual
///   source content
/// Kind: transcript
/// Not a type: Private source capture retains the exact source origin immutable native model and
///   intrinsically completed findings. A consuming replay encodes and decodes that same held model
///   once. Raw replay exposes no writer admission. Accepted replay first consumes completed
///   diagnostics through ParseWarnings and actual recovery admission.  Actual picture filenames
///   three picture segments two timing segments one continuation and the independent snapshot
///   require native lexical lowering and rendered structure. The final rendering after ownership
///   transfer subsumes its earlier identical rendering.
/// State: [spec-curated-inputs]
/// Concurrency: [spec-curated-isolation]
#[test]
fn authored_comments_keep_picture_timing_and_continuation_order() {
    let source = SOURCE.to_owned();
    let parser = TreeSitterParser::new().expect("grammar");
    let errors = ErrorCollector::new();
    let admitted = parse_source_with_parser(&parser, &source)
        .admit(
            TranscriptName::for_path(std::path::Path::new("comment-media-segments.cha")),
            &errors,
        )
        .expect("authored mixed-media reference is valid");
    assert!(errors.is_empty(), "{:?}", errors.to_vec());
    let owned = admitted.into_owned();
    drop(source);
    assert_eq!(owned.source(), SOURCE);
    let valid = owned.into_valid_file();
    assert!(valid.diagnostics().is_empty());
    assert_eq!(valid.to_chat_string(), SOURCE);

    let document = valid.document();
    let utterance = document.utterances().next().expect("authored utterance");
    let comment = utterance.com().expect("authored comment tier");
    // Independent semantic checks make an omitted/reclassified picture fail
    // before a new snapshot can be mistaken for an accepted observation.
    assert!(matches!(
        comment.content.segments.first(),
        Some(BulletContentSegment::Picture(picture))
            if picture.filename == "images/frame-01.png"
    ));
    assert_eq!(
        comment
            .content
            .segments
            .iter()
            .filter(|segment| matches!(segment, BulletContentSegment::Picture(_)))
            .count(),
        3
    );
    assert_eq!(
        comment
            .content
            .segments
            .iter()
            .filter(|segment| matches!(segment, BulletContentSegment::Bullet(_)))
            .count(),
        2
    );
    assert_eq!(
        comment
            .content
            .segments
            .iter()
            .filter(|segment| matches!(segment, BulletContentSegment::Continuation))
            .count(),
        1
    );
    let headers: Vec<_> = document
        .headers()
        .filter_map(|header| {
            let Header::Comment { content, .. } = header else {
                return None;
            };
            Some(content)
        })
        .collect();
    let action = utterance.act().expect("authored action tier");
    insta::assert_json_snapshot!(
        "authored_comment_media_segments",
        (&headers, &comment.content, &action.content)
    );
}

/// Guards: Rejected media bullets preserve exact source and cannot become accepted timing through
///   JSON
/// Kind: wire
/// Not a type: Private source capture retains the exact source origin immutable native model and
///   intrinsically completed findings. A consuming replay encodes and decodes that same held model
///   once. Raw replay exposes no writer admission. Accepted replay first consumes completed
///   diagnostics through ParseWarnings and actual recovery admission.  Authored overflow and
///   all-zero media pairs must retain their exact located spelling and surrounding line across both
///   backends and nine structured text carriers. Native header-fragment diagnostics at origin 173
///   retain their own public boundary. Real serde must preserve invalidity: the JSON is refused
///   as recovered, for a header carrier and a dependent-tier carrier alike.
/// State: [spec-curated-inputs]
/// Concurrency: [spec-curated-isolation]
#[test]
fn rejected_bullet_segments_preserve_source_and_invalidity() {
    use talkbank_model::{ChatParser, ErrorCode};
    fn check(parser: &impl ChatParser, source: &str) {
        let captured = crate::source_capture::NativeCapture::observe(parser, source, 0).replay();
        let file = captured.native();
        assert!(
            captured
                .diagnostics()
                .iter()
                .any(|e| e.code == ErrorCode::InvalidMediaBullet)
        );
        let spelling = &source[source.find('\u{15}').expect("opening delimiter")..];
        let spelling = &spelling[..spelling[1..].find('\u{15}').expect("closing delimiter") + 2];
        fn contents(
            file: &(impl talkbank_model::ReadChatFile + ?Sized),
        ) -> Vec<&talkbank_model::BulletContent> {
            use talkbank_model::DependentTier;
            let mut result: Vec<_> = file
                .headers()
                .filter_map(|h| {
                    let Header::Comment { content } = h else {
                        return None;
                    };
                    Some(content.as_bullet_content())
                })
                .collect();
            for utterance in file.utterances() {
                for entry in &utterance.dependent_tiers {
                    let content = if let DependentTier::Act(t) = &entry.tier {
                        &t.content
                    } else if let DependentTier::Cod(t) = &entry.tier {
                        t.content()
                    } else if let DependentTier::Add(t) = &entry.tier {
                        &t.content
                    } else if let DependentTier::Com(t) = &entry.tier {
                        &t.content
                    } else if let DependentTier::Exp(t) = &entry.tier {
                        &t.content
                    } else if let DependentTier::Gpx(t) = &entry.tier {
                        &t.content
                    } else if let DependentTier::Int(t) = &entry.tier {
                        &t.content
                    } else if let DependentTier::Sit(t) = &entry.tier {
                        &t.content
                    } else if let DependentTier::Spa(t) = &entry.tier {
                        &t.content
                    } else {
                        continue;
                    };
                    result.push(content);
                }
            }
            result
        }
        let raw = contents(file)
            .into_iter()
            .flat_map(|c| c.segments.iter())
            .find_map(|s| {
                let BulletContentSegment::UnparsedBullet(raw) = s else {
                    return None;
                };
                Some(raw)
            })
            .expect("explicit rejected bullet");
        assert_eq!(raw.source(), spelling);
        let span = raw.location().span().expect("located source");
        assert_eq!(captured.native_text(span), Some(spelling));
        assert!(
            file.unvalidated_text()
                .into_unvalidated_string()
                .contains(spelling)
        );
        let source_line = source
            .lines()
            .find(|line| line.contains(spelling))
            .expect("bullet line");
        assert!(
            file.unvalidated_text()
                .into_unvalidated_string()
                .contains(source_line),
            "surrounding content and order retained"
        );
        if source_line.starts_with("@Comment:") {
            let errors = ErrorCollector::new();
            let outcome = parser.parse_header(source_line, 173, &errors);
            assert!(
                errors
                    .to_vec()
                    .iter()
                    .any(|e| e.code == ErrorCode::InvalidMediaBullet)
            );
            // The Tree-sitter header-fragment boundary rejects any lowering
            // diagnostics. Native header recovery retains its explicit payload.
            if let talkbank_model::ParseOutcome::Parsed(header) = outcome {
                let Header::Comment { content } = header else {
                    panic!("comment variant")
                };
                let raw = content
                    .as_bullet_content()
                    .segments
                    .iter()
                    .find_map(|s| {
                        let BulletContentSegment::UnparsedBullet(raw) = s else {
                            return None;
                        };
                        Some(raw)
                    })
                    .expect("fragment recovery");
                assert_eq!(raw.source(), spelling);
                let span = raw.location().span().expect("fragment location");
                assert_eq!(
                    span.start(),
                    173 + source_line.find(spelling).expect("bullet position")
                );
                assert_eq!(span.end() - span.start(), spelling.len());
            }
        }
        assert!(
            std::str::from_utf8(captured.json())
                .unwrap()
                .contains("unparsed_bullet")
        );
        // Every carrier, header or dependent tier, records the damage (the
        // header line's record, the tier's record), so the JSON is refused
        // as recovered, never admitted and never left to validation.
        match captured.imported() {
            Err(talkbank_model::validation::JsonImportRefusal::Recovered(_)) => {}
            Ok(_) => panic!("a rejected bullet is never admitted through JSON"),
            Err(other) => panic!("{source_line:?}: refused, but not as recovered: {other}"),
        }
        {
            let document = file;
            let errors = ErrorCollector::new();
            document.clone().report(
                talkbank_model::validation::ReportCoverage::new(
                    talkbank_model::RuleSelection::new(),
                    talkbank_model::validation::AlignmentValidation::Structure,
                ),
                &errors,
                TranscriptName::Anonymous,
            );
            assert!(
                errors
                    .to_vec()
                    .iter()
                    .any(|e| e.code == ErrorCode::InvalidMediaBullet),
                "recovery must never validate"
            );
            assert!(
                !contents(document)
                    .into_iter()
                    .flat_map(|c| c.segments.iter())
                    .any(|s| matches!(s, BulletContentSegment::Bullet(_)))
            );
        }
    }
    let native = talkbank_parser_re2c::Re2cParser::new();
    let tree = TreeSitterParser::new().expect("grammar");
    for title in [
        "comment-header-overflow-is-not-a-zero-timestamp.cha",
        "overflow-only-the-inline-start-timestamp.cha",
        "overflow-only-the-inline-end-timestamp.cha",
        "an-inline-dependent-tier-bullet-rejects-the-all-zero-pair.cha",
    ] {
        let source =
            talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E360/{title}"));
        let source = source.as_str();
        if source.contains("%com:\t") {
            // The nine structured text tiers share one recovery/validation owner.
            for label in [
                "act", "cod", "add", "com", "exp", "gpx", "int", "sit", "spa",
            ] {
                let source = source.replace("%com:\t", &format!("%{label}:\t"));
                check(&native, &source);
                check(&tree, &source);
            }
        } else {
            check(&native, source);
            check(&tree, source);
        }
    }
}
