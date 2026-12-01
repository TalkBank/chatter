//! Every registered bullet-text family retains its actual unreadable-body marker.

use talkbank_model::{CompletedDiagnostics, ErrorCode, ErrorFreeChatFile, ParseProduct, WriteChat};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::TestError;

mod fixtures {
    use talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind;
    use talkbank_model::model::dependent_tier::StandardTierBody;
    use talkbank_parser_tests::from_source::SingleSpeaker;

    /// Only registered bullet-text families issue these fixture capabilities.
    pub(super) struct BulletTier(StandardDependentTierKind);

    impl BulletTier {
        pub(super) fn all() -> impl Iterator<Item = Self> {
            StandardDependentTierKind::ALL
                .iter()
                .copied()
                .filter_map(|kind| {
                    let StandardTierBody::BulletText(_) = kind.body() else {
                        return None;
                    };
                    Some(Self(kind))
                })
        }

        pub(super) fn label(&self) -> &'static str {
            self.0.key()
        }

        pub(super) fn source(&self, body: &str) -> String {
            SingleSpeaker::english(&format!("*CHI:\thello .\n%{}:\t{body}", self.label())).source()
        }
    }
}

// Test concurrency talkbank-parser-tests-text-tier-missing-content-isolation: each parser and
// candidate source is invocation-owned. The registered tier population is immutable.

// Test state talkbank-parser-tests-text-tier-missing-content-state: typed in-memory source
// fixtures use actual native parsing. No external filesystem or process is required.

/// Guards: Unstartable bullet bodies retain exact located unreadable markers
/// Kind: boundary
/// Not a type: Private BulletTier capability construction selects registered
///   StandardDependentTierKind values only through their BulletText body classification. The shared
///   source builder supplies the document scaffold. CompletedDiagnostics and ErrorFreeChatFile
///   distinguish failed body parsing from admitted ordinary text. Each of nine registered
///   bullet-text tier dispatches must report one E316 at the actual NAK byte and retain exactly its
///   own tier label as an unreadable marker.
/// State: [talkbank-parser-tests-text-tier-missing-content-state]
/// Concurrency: [talkbank-parser-tests-text-tier-missing-content-isolation]
#[test]
fn a_tier_body_that_cannot_start_reports_missing_content() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let mut witnessed = 0;
    for tier in fixtures::BulletTier::all() {
        let source = tier.source("\u{15}hello");
        let ParseProduct::Built { file, diagnostics } = ParseProduct::parse(&parser, &source)
        else {
            panic!("unreadable text retains the document");
        };
        let completed = CompletedDiagnostics::admit(diagnostics).expect("native parse completes");
        let [finding] = completed.diagnostics() else {
            panic!("one unreadable text body has one finding");
        };
        assert_eq!(finding.code, ErrorCode::UnparsableContent);
        let span = finding.location.span().expect("located unreadable body");
        assert_eq!(source.get(span.to_range()), Some("\u{15}"));
        let entries: Vec<_> = file
            .utterances()
            .flat_map(|turn| &turn.dependent_tiers)
            .collect();
        let [entry] = entries.as_slice() else {
            panic!("one authored dependent tier");
        };
        let talkbank_model::DependentTier::UnreadableText(marker) = &entry.tier else {
            panic!("rejected text retains its unreadable marker");
        };
        assert_eq!(marker.label(), tier.label());
        witnessed += 1;
    }
    assert_eq!(
        witnessed, 9,
        "all authored bullet-text families are exercised"
    );
    Ok(())
}

/// Guards: Ordinary text bodies retain admitted variant and exact content
/// Kind: boundary
/// Not a type: Private BulletTier capability construction selects registered
///   StandardDependentTierKind values only through their BulletText body classification. The shared
///   source builder supplies the document scaffold. CompletedDiagnostics and ErrorFreeChatFile
///   distinguish failed body parsing from admitted ordinary text. Each registered bullet-text tier
///   must admit hello with no warnings and preserve exactly one correctly labeled payload and
///   serialized line.
/// State: [talkbank-parser-tests-text-tier-missing-content-state]
/// Concurrency: [talkbank-parser-tests-text-tier-missing-content-isolation]
#[test]
fn a_tier_body_that_starts_normally_reports_nothing_missing() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let mut witnessed = 0;
    for tier in fixtures::BulletTier::all() {
        let source = tier.source("hello");
        let file = ErrorFreeChatFile::admit(ParseProduct::parse(&parser, &source))
            .expect("ordinary bullet-text source admits cleanly");
        assert!(file.warnings().is_empty());
        let entries: Vec<_> = file
            .utterances()
            .flat_map(|turn| &turn.dependent_tiers)
            .collect();
        let [entry] = entries.as_slice() else {
            panic!("one authored dependent tier");
        };
        assert_eq!(entry.kind(), tier.label());
        assert_eq!(
            entry.tier.to_chat_string(),
            format!("%{}:\thello", tier.label())
        );
        witnessed += 1;
    }
    assert_eq!(
        witnessed, 9,
        "all authored bullet-text families are exercised"
    );
    Ok(())
}
