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

//! Per-domain alignment-unit counting, over main tiers the parser built.
//!
//! # What this replaces
//!
//! `talkbank-model`'s `alignment/helpers/tests.rs` built each item by hand
//! (`Word::new_unchecked("&~gaga", "gaga").with_category(WordCategory::Nonword)`,
//! `Separator::Comma { span: Span::DUMMY }`) and asserted what
//! `count_tier_positions` made of it per domain. Each stated the CHAT it meant
//! twice, and nothing checked that `&~gaga` parses to a `Nonword`. Here each
//! row is the utterance as written, and the content is what the parser
//! builds.
//!
//! # The count is over the WHOLE tier
//!
//! The originals counted an isolated item. A parsed tier carries the item in
//! context (a retrace needs something after it; a separator sits between
//! words), so each row's `what` states the arithmetic, and each row asserts
//! only the domains its original asserted: a value nobody adjudicated is not
//! pinned here by accident.
//!
//! # Every fixture states its validity
//!
//! Six rows are invalid CHAT on purpose (`XXX`, `Xxx`, `Yyy` and `Www` are
//! E241, `100_200` is E220, `&+fr [: word]` is E387) and say so; the helper
//! refuses any other verdict.

use talkbank_model::alignment::helpers::{PositionalDomain, count_tier_positions};
use talkbank_model::model::UtteranceContent;
use talkbank_parser_tests::from_source::SingleSpeaker;
use talkbank_parser_tests::test_error::TestError;

struct Row {
    what: &'static str,
    utterance: &'static str,
    /// The validation verdict the fixture is expected to carry.
    codes: &'static [&'static str],
    /// The domains the original test asserted, with the count over the whole
    /// parsed tier.
    counts: &'static [(Projection, usize)],
}

#[derive(Clone, Copy, Debug)]
enum Projection {
    Positions(PositionalDomain),
    Wor,
}

use PositionalDomain::{Mor, Pho, Sin};
use Projection::{Positions, Wor};

const ROWS: &[Row] = &[
    Row {
        what: "retrace: %mor skips retraced content; %pho and %wor count it (1 retraced + 1 word)",
        utterance: "<hello> [//] hello .",
        codes: &[],
        counts: &[(Positions(Mor), 1), (Positions(Pho), 2), (Wor, 2)],
    },
    Row {
        what: "replacement: %mor follows the two replacement words; %pho and %wor the one spoken form",
        utterance: "goed [: went home] .",
        codes: &[],
        counts: &[(Positions(Mor), 2), (Positions(Pho), 1), (Wor, 1)],
    },
    Row {
        what: "canonical untranscribed markers stay outside %mor and %wor and all enter %pho",
        utterance: "xxx yyy www .",
        codes: &[],
        counts: &[(Positions(Mor), 0), (Positions(Pho), 3), (Wor, 0)],
    },
    Row {
        what: "uppercase XXX is illegal (E241) and still untranscribed for %mor",
        utterance: "XXX .",
        codes: &["E241"],
        counts: &[(Positions(Mor), 0)],
    },
    Row {
        what: "mixed-case Xxx is illegal (E241) and still untranscribed for %mor",
        utterance: "Xxx .",
        codes: &["E241"],
        counts: &[(Positions(Mor), 0)],
    },
    Row {
        what: "mixed-case Yyy is illegal (E241) and still untranscribed for %mor",
        utterance: "Yyy .",
        codes: &["E241"],
        counts: &[(Positions(Mor), 0)],
    },
    Row {
        what: "mixed-case Www is illegal (E241) and still untranscribed for %mor",
        utterance: "Www .",
        codes: &["E241"],
        counts: &[(Positions(Mor), 0)],
    },
    Row {
        what: "a timestamp-shaped token (E220) is %wor metadata, not a %wor slot; %mor unchanged",
        utterance: "100_200 .",
        codes: &["E220"],
        counts: &[(Wor, 0), (Positions(Mor), 1)],
    },
    Row {
        what: "comma is a tag marker for %mor (2 words + 1), nothing for %pho and %wor",
        utterance: "hello , world .",
        codes: &[],
        counts: &[(Positions(Mor), 3), (Positions(Pho), 2), (Wor, 2)],
    },
    Row {
        what: "colon is not a tag marker for %mor (2 words + 0), nothing for %pho and %wor",
        utterance: "hello : world .",
        codes: &[],
        counts: &[(Positions(Mor), 2), (Positions(Pho), 2), (Wor, 2)],
    },
    Row {
        what: "tag marker counts for %mor (2 words + 1)",
        utterance: "hello \u{201E} world .",
        codes: &[],
        counts: &[(Positions(Mor), 3)],
    },
    Row {
        what: "vocative marker counts for %mor (2 words + 1)",
        utterance: "hello \u{2021} world .",
        codes: &[],
        counts: &[(Positions(Mor), 3)],
    },
    Row {
        what: "retraced group: %mor skips it (2 trailing words); %pho, %sin and %wor count it (2 + 2)",
        utterance: "<hi there> [//] hi there .",
        codes: &[],
        counts: &[
            (Positions(Mor), 2),
            (Positions(Pho), 4),
            (Positions(Sin), 4),
            (Wor, 4),
        ],
    },
    Row {
        what: "a pause is a %pho unit (1 + 1 word) and nothing for %mor, %sin, %wor",
        utterance: "(.) hello .",
        codes: &[],
        counts: &[
            (Positions(Pho), 2),
            (Positions(Mor), 1),
            (Positions(Sin), 1),
            (Wor, 1),
        ],
    },
    Row {
        what: "a %pho group is one %pho unit and expands to 2 for %mor and %wor",
        utterance: "\u{2039}hi there\u{203A} .",
        codes: &[],
        counts: &[(Positions(Pho), 1), (Wor, 2), (Positions(Mor), 2)],
    },
    Row {
        what: "a %sin group is one %sin unit and expands to 2 for %mor and %wor",
        utterance: "\u{3014}hi there\u{3015} .",
        codes: &[],
        counts: &[(Positions(Sin), 1), (Wor, 2), (Positions(Mor), 2)],
    },
    Row {
        what: "a fragment with a replacement (E387) is excluded from %pho and from %wor",
        utterance: "&+fr [: word] .",
        codes: &["E387"],
        counts: &[(Positions(Pho), 0), (Wor, 0)],
    },
    Row {
        what: "a nonword (&~) is excluded from %wor and counted by %pho",
        utterance: "&~gaga .",
        codes: &[],
        counts: &[(Wor, 0), (Positions(Pho), 1)],
    },
    Row {
        what: "a fragment (&+) is excluded from %wor and counted by %pho",
        utterance: "&+fr .",
        codes: &[],
        counts: &[(Wor, 0), (Positions(Pho), 1)],
    },
    Row {
        what: "a filler (&-) is a real spoken word and IS a %wor slot",
        utterance: "&-um .",
        codes: &[],
        counts: &[(Wor, 1)],
    },
    Row {
        what: "OCSC 4009: the retraced word counts for %wor, the retraced fragment does not (1 + 1); %mor skips the retrace (1)",
        utterance: "<one &+ss> [/] one .",
        codes: &[],
        counts: &[(Positions(Mor), 1), (Wor, 2)],
    },
    Row {
        what: "OCSC 4026: four retraced words count for %wor, the retraced xxx does not (4 + 5)",
        utterance: "<a pumpkin and a xxx> [/] a pumpkin and a house .",
        codes: &[],
        counts: &[(Wor, 9)],
    },
];

/// Guards: Real CHAT words, groups, pauses, replacements and separators occupy the
///   declared number of positions in each pertinent tier.
/// Kind: policy
/// Not a type: Typed position payloads rule out an unrelated tier's words and units.
///   The parser and membership policy still determine how many of the authored
///   constructs in each row enter that payload.
/// State: Each authored row owns an in-memory native parse with declared findings.
/// Concurrency: The source, parser and resulting models are local to each row.
#[test]
fn every_domain_count_holds_over_a_parsed_tier() -> Result<(), TestError> {
    let mut wrong = Vec::new();
    for row in ROWS {
        let lines = format!("*CHI:\t{}", row.utterance);
        let main = match SingleSpeaker::english(&lines).main_tier(row.codes) {
            Ok(main) => main,
            Err(err) => {
                wrong.push(format!("{}: {err}", row.what));
                continue;
            }
        };
        for &(domain, want) in row.counts {
            // `%wor` has no count of its own: its slots are the projection's.
            let got = match domain {
                Projection::Positions(positional) => {
                    count_tier_positions(&main.content.content, positional)
                }
                Projection::Wor => main.wor_projection().slot_count().get(),
            };
            if got != want {
                wrong.push(format!(
                    "{}: {domain:?} counted {got}, expected {want}",
                    row.what
                ));
            }
        }
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(TestError::Failure(wrong.join("\n")))
    }
}

/// Guards: Written marker, composite and phonetic bodies can share cleaned letters.
///   Lexical counting includes the composite and phonetic words. MOR excludes both from
///   positions, and WOR selects just the shortened and timing-shaped fillers.
/// Kind: policy
/// Not a type: Once admitted, the roles are distinct. The CHAT bytes decide which roles
///   and marker projections the parser admits and which words the two policies select.
/// State: One in-memory native parse, with E220 from the digit-bearing filler.
/// Concurrency: The parser, source and projection belong to this test.
#[test]
fn authored_roles_precede_marker_and_timing_projection() -> Result<(), TestError> {
    use talkbank_model::model::{
        AuthoredWordRole, CountingPolicy, LexicalSpelling, OmissionKind, UntranscribedStatus,
        VocalizationKind, WordInclusion,
    };

    let main = SingleSpeaker::english("*CHI:\txxx x(x)x xxx@u 0xxx &+xxx &-xxx &-xx &-100_200 .")
        .main_tier(&["E220"])?;
    let words: Vec<_> = main
        .content
        .content
        .iter()
        .map(|item| {
            let UtteranceContent::Word(word) = item else {
                return Err(TestError::Failure("Expected an authored word".to_owned()));
            };
            Ok(word.as_ref())
        })
        .collect::<Result<_, TestError>>()?;
    assert!(
        words.iter().map(|word| word.authored_role()).eq([
            AuthoredWordRole::Untranscribed(UntranscribedStatus::Unintelligible),
            AuthoredWordRole::Lexical(LexicalSpelling::Orthographic),
            AuthoredWordRole::Lexical(LexicalSpelling::Phonetic),
            AuthoredWordRole::Omission(OmissionKind::Standard),
            AuthoredWordRole::Vocalization(VocalizationKind::Fragment),
            AuthoredWordRole::Vocalization(VocalizationKind::Filler),
            AuthoredWordRole::Vocalization(VocalizationKind::Filler),
            AuthoredWordRole::Vocalization(VocalizationKind::Filler),
        ]
        .iter())
    );
    assert!(
        words
            .iter()
            .filter(|word| {
                CountingPolicy::LEXICAL.treatment(word.authored_role()) == WordInclusion::Include
            })
            .map(|word| word.to_chat())
            .eq(["x(x)x", "xxx@u"])
    );
    for (domain, expected) in [(Mor, 0), (Pho, 7), (Sin, 7)] {
        assert_eq!(
            count_tier_positions(&main.content.content, domain),
            expected,
            "{domain:?}"
        );
    }
    let projection = main.wor_projection();
    let authored = projection
        .source_content()
        .map(|source| {
            let UtteranceContent::Word(word) = source.content() else {
                return Err(TestError::Failure(
                    "The authored-role fixture selects bare words".to_owned(),
                ));
            };
            Ok(word.to_chat())
        })
        .collect::<Result<Vec<_>, TestError>>()?;
    assert_eq!(authored, ["&-xx", "&-100_200"]);
    Ok(())
}

/// Guards: One source replacement inside repetition and one outside it select
///   different word streams under source inspection, lexical counting and
///   lexical counting with retraces included.
/// Kind: policy
/// Not a type: The selected policy is closed. The authored brackets and markers
///   still determine where the original and correction enter the stream.
/// State: The native parser consumes the committed retrace reference bytes.
/// Concurrency: The parser and selected word streams belong to this test.
#[test]
fn program_counting_selects_retrace_and_replacement_scopes() -> Result<(), TestError> {
    use talkbank_model::alignment::helpers::visit_counted_words;
    use talkbank_model::model::{CountingPolicy, RetraceCounting};
    use talkbank_parser_tests::from_source::{Rules, parsed_document};

    let source = include_str!("../../../../corpus/reference/annotation/retrace.cha");
    let document = parsed_document(source, &[], Rules::Default)?;
    let utterance = document
        .utterances()
        .nth(7)
        .ok_or_else(|| TestError::Failure("Missing replacement and repetition control".into()))?;
    let words = |policy| {
        let mut words = Vec::new();
        visit_counted_words(&utterance.main.content.content, policy, |word| {
            words.push(word.cleaned_text());
        });
        words
    };
    assert_eq!(words(CountingPolicy::WRITTEN), ["male", "male"]);
    assert_eq!(words(CountingPolicy::LEXICAL), ["female"]);
    assert_eq!(
        words(CountingPolicy {
            retraced: RetraceCounting::Include,
            ..CountingPolicy::LEXICAL
        }),
        ["female", "female"]
    );
    Ok(())
}

/// Guards: Selecting a correction stops the nested position walk and keeps the
///   correction's spelling, exact span and original replacement anchor.
/// Kind: contract
/// Not a type: The domain types select the payload family. Actual grouped CHAT
///   still determines callback order, the extent of a replacement and which
///   words share that extent.
/// State: The native parser consumes one authored transcript.
/// Concurrency: The fixture, parsed tier and callback observations are local.
#[test]
fn nested_replacement_keeps_its_correction_and_spoken_original() -> Result<(), TestError> {
    use std::ops::ControlFlow;
    use talkbank_model::WriteChat;
    use talkbank_model::alignment::helpers::{
        try_visit_mor_positions, visit_pho_words, visit_sin_positions,
    };
    use talkbank_parser_tests::from_source::{Rules, parsed_document};

    let fixture = SingleSpeaker::english("*CHI:\tbefore <goed [: went home] after> [!] end .");
    let source = fixture.source();
    let file = parsed_document(&source, &[], Rules::Default)?;
    let utterance = file.utterances().next().expect("one authored utterance");
    let content = &utterance.main.content.content;
    let mut visited = Vec::new();
    let ControlFlow::Break(selected) = try_visit_mor_positions(content, &mut |position| {
        visited.push(position.to_chat_string());
        if position.index().as_usize() == 1 {
            ControlFlow::Break(position)
        } else {
            ControlFlow::Continue(())
        }
    }) else {
        return Err(TestError::Failure("the correction was not visited".into()));
    };
    assert_eq!(visited, ["before", "went"]);
    assert_eq!(
        selected.cleaned_word().map(|text| text.as_str()),
        Some("went")
    );
    let spelling = |location: talkbank_model::Location| {
        location.span().and_then(|span| source.get(span.to_range()))
    };
    assert_eq!(spelling(selected.location()), Some("went"));
    assert_eq!(
        selected.anchor_location().and_then(spelling),
        Some("goed [: went home]")
    );

    let mut spoken = Vec::new();
    visit_pho_words(content, &mut |position| {
        spoken.push((
            position.index().as_usize(),
            position.word().to_chat_string(),
        ));
    });
    assert_eq!(
        spoken,
        [
            (0, "before".into()),
            (1, "goed".into()),
            (2, "after".into()),
            (3, "end".into())
        ]
    );
    let mut signed = Vec::new();
    visit_sin_positions(content, &mut |position| {
        signed.push(position.to_chat_string())
    });
    assert_eq!(signed, ["before", "goed", "after", "end"]);
    Ok(())
}
