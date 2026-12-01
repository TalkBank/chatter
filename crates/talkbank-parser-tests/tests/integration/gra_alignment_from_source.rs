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

//! `%mor` to `%gra` alignment, over tiers the parser built.
//!
//! # What this replaces
//!
//! `talkbank-model`'s `alignment/gra/tests.rs` built each `MorTier` from
//! `Mor::new(MorWord::new(PosCategory::new("pron"), "I"))` beside a
//! `Terminator::Period { span: Span::DUMMY }`, and each `GraTier` from
//! `GrammaticalRelation::new(1, 2, "SUBJ".try_into().unwrap())`. Here each case is the two tiers
//! as written under a main tier, and the tiers are whatever the parser
//! builds.
//!
//! # What moving them found
//!
//! `SUBJ`, which the originals wrote, is not a Universal Dependencies
//! relation: it is E761 (`OBL` and `IOBJ`, which they also wrote, are). The
//! relation label is irrelevant to alignment, which counts, so that row uses
//! `NSUBJ` and every fixture is valid CHAT. And a `%gra` tier of
//! one `PUNCT` relation with no `ROOT` is E722, so the terminator-only row
//! says so; the alignment it asserts is unchanged.

use talkbank_model::alignment::GraIndex;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::from_source::SingleSpeaker;
use talkbank_parser_tests::test_error::TestError;

struct GraCase {
    main: &'static str,
    mor: &'static str,
    gra: &'static str,
    codes: &'static [&'static str],
    rows: &'static [(Option<usize>, Option<usize>)],
    fragments: &'static [&'static str],
}

/// Guards: Native MOR/GRA pairing preserves clitic hosts, punctuation, complete/gap rows and the
///   actual diagnostic columns and missing/extra glyphs across all six retained source shapes.
/// Kind: contract
/// Not a type: GraPairing borrows actual source tiers and their completed result, while private
///   metadata and immutable tier access prevent stale or foreign attachments. Actual source bytes
///   still determine lexical expansion, count disagreements and explanatory diagnostic text.
/// State: One native parser handles the six independent original fixtures. Each declared verdict
///   retains its immutable ModelReview through row, host and diagnostic observations. The reviews
///   reuse actual computations, and the duplicated go/extra-relations source is admitted once.
/// Concurrency: Parser, reviews, pairing borrows and expected values belong to this one local
///   contract. No filesystem, external service, process or clock is involved.
#[test]
fn native_gra_pairing_retains_rows_hosts_and_diagnostic_columns() -> Result<(), TestError> {
    let parser = TreeSitterParser::new().map_err(|error| TestError::Failure(error.to_string()))?;
    for case in [
        GraCase {
            main: "I go home .",
            mor: "pron|I verb|go noun|home .",
            gra: "1|2|NSUBJ 2|0|ROOT 3|2|OBL 4|2|PUNCT",
            codes: &[],
            rows: &[
                (Some(0), Some(0)),
                (Some(1), Some(1)),
                (Some(2), Some(2)),
                (Some(3), Some(3)),
            ],
            fragments: &[],
        },
        GraCase {
            main: "it's .",
            mor: "pron|it~aux|be .",
            gra: "1|2|EXPL 2|0|ROOT 3|2|PUNCT",
            codes: &[],
            rows: &[(Some(0), Some(0)), (Some(1), Some(1)), (Some(2), Some(2))],
            fragments: &[],
        },
        GraCase {
            main: "a b c .",
            mor: "verb|a verb|b verb|c .",
            gra: "1|0|ROOT",
            codes: &["E720"],
            rows: &[
                (Some(0), Some(0)),
                (Some(1), None),
                (Some(2), None),
                (Some(3), None),
            ],
            fragments: &[],
        },
        GraCase {
            main: "go .",
            mor: "verb|go .",
            gra: "1|0|ROOT 2|1|PUNCT 3|1|OBJ",
            codes: &["E720"],
            rows: &[(Some(0), Some(0)), (Some(1), Some(1)), (None, Some(2))],
            fragments: &["verb|go", "3|1|OBJ", "⊕"],
        },
        GraCase {
            main: "&=laughs .",
            mor: ".",
            gra: "1|0|PUNCT",
            codes: &["E722"],
            rows: &[(Some(0), Some(0))],
            fragments: &[],
        },
        GraCase {
            main: "I'll give you .",
            mor: "pron|I~aux|will verb|give pron|you .",
            gra: "1|3|NSUBJ 2|3|AUX 3|0|ROOT",
            codes: &["E720"],
            rows: &[
                (Some(0), Some(0)),
                (Some(1), Some(1)),
                (Some(2), Some(2)),
                (Some(3), None),
                (Some(4), None),
            ],
            fragments: &[
                "%mor chunks",
                "%gra relations",
                "pron|I",
                "aux|will",
                "1|3|NSUBJ",
                "⊖",
            ],
        },
    ] {
        let lines = format!(
            "*CHI:\t{}\n%mor:\t{}\n%gra:\t{}",
            case.main, case.mor, case.gra
        );
        let review = SingleSpeaker::english(&lines).reviewed(&parser, case.codes)?;
        let utterance = review
            .document()
            .utterances()
            .next()
            .ok_or_else(|| TestError::Failure("fixture utterance".into()))?;
        let pairing = utterance
            .gra_pairing()
            .map_err(|error| TestError::Failure(error.to_string()))?;
        let alignment = pairing.alignment();
        let rows: Vec<_> = alignment
            .pairs()
            .map(|row| {
                (
                    row.mor_chunk_index.map(|i| i.as_usize()),
                    row.gra_index.map(|i| i.as_usize()),
                )
            })
            .collect();
        assert_eq!(rows, case.rows, "{}", case.main);
        let mismatch = case.codes.contains(&"E720");
        assert_eq!(alignment.is_error_free(), !mismatch);
        assert_eq!(alignment.errors().len(), usize::from(mismatch));
        if let Some(error) = alignment.errors().first() {
            assert_eq!(error.code.as_str(), "E720");
            for fragment in case.fragments {
                assert!(
                    error.message.contains(fragment),
                    "{fragment} in {}",
                    error.message
                );
            }
        }
        if case.main == "it's ." {
            let first = pairing.source_of(GraIndex::new(0)).expect("main chunk");
            let clitic = pairing
                .source_of(GraIndex::new(1))
                .expect("post-clitic chunk");
            let punctuation = pairing
                .source_of(GraIndex::new(2))
                .expect("punctuation chunk");
            assert_eq!(
                first.host(),
                Some(talkbank_model::alignment::MorItemIndex::new(0))
            );
            assert_eq!(clitic.host(), first.host());
            assert_eq!(clitic.chunk().lemma(), Some("be"));
            assert_eq!(clitic.index().as_usize(), 1);
            assert_eq!(punctuation.host(), None);
        }
    }
    Ok(())
}
