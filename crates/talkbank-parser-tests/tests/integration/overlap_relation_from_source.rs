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

//! The file-level CA overlap relation, decided over dialogues the parser
//! built: one row per branch of the matching rule and of region closing.
//!
//! # What this replaces
//!
//! Seven tests of the old matcher (`analyze_file_overlaps`), each pinning one
//! group count, and two corpus tests that pinned E347's multiplicity and its
//! location over the E347 spec fixtures. The relation now owns every one of
//! those facts, so they are rows of two decision tables: what each opening
//! settles on (evidence, preference or reason) and what each end closes.
//! Each row also states the exact diagnostics, and every overlap diagnostic
//! must point at its marker, not at the utterance or another speaker's line.
//!
//! Types already exclude a bottom answering a bottom and a top region closed
//! by a bottom end; the rows are the choices no type can make: which of the
//! well-typed partners the rule picks.
//!
//! The `Dialogue` fixture declares CHI, MOT and EXP; only same versus
//! different speaker, and line order, matter here.

use talkbank_model::model::overlaps::{
    BottomStatus, ClosedRegion, Closing, EndFault, FileOverlaps, OpeningId, Region,
    RequiredCloseIndex, TopId, TopStatus,
};
use talkbank_parser_tests::from_source::{Dialogue, Rules, reviewed_fixture};
use talkbank_parser_tests::repo_paths::spec_example;
use talkbank_parser_tests::test_error::TestError;

/// One table row: its name, the dialogue's `(speaker, body)` lines, the
/// exact diagnostic codes, and the expected rendering.
type Row<'a> = (
    &'a str,
    &'a [(&'a str, &'a str)],
    &'a [&'a str],
    &'a [&'a str],
);

/// Each opening in document order: `T`/`B`, speaker, utterance, and its
/// status. A bottom's partner is named by its top's position among the tops.
fn openings(overlaps: &FileOverlaps) -> Vec<String> {
    let top_number = |id: TopId| overlaps.top_ids().position(|top| top == id).unwrap();
    let mut rows: Vec<(_, String)> = Vec::new();
    for top in overlaps.tops() {
        let facts = top.opening().facts();
        let status = match top.status() {
            TopStatus::Settled(_) => "settled".to_owned(),
            TopStatus::Proposed(_) => "proposed".to_owned(),
            TopStatus::Unresolved(reason) => reason.reason().as_str().to_owned(),
        };
        rows.push((
            facts.order(),
            format!(
                "T {} u{} {status}",
                facts.speaker().as_str(),
                facts.utterance()
            ),
        ));
    }
    for bottom in overlaps.bottoms() {
        let facts = bottom.opening().facts();
        let status = match bottom.status() {
            BottomStatus::Settled { top, evidence } => {
                format!("-> T#{} {}", top_number(*top), evidence.as_str())
            }
            BottomStatus::Proposed { top, preference } => {
                format!("-> T#{} {}", top_number(*top), preference.as_str())
            }
            BottomStatus::Unresolved(reason) => reason.reason().as_str().to_owned(),
        };
        rows.push((
            facts.order(),
            format!(
                "B {} u{} {status}",
                facts.speaker().as_str(),
                facts.utterance()
            ),
        ));
    }
    rows.sort_by_key(|(order, _)| *order);
    rows.into_iter().map(|(_, row)| row).collect()
}

/// Each region and stray end: what opened it and how it closed.
fn closings(overlaps: &FileOverlaps) -> Vec<String> {
    let opening = |id: OpeningId| {
        let facts = overlaps.opening_facts(id);
        let side = match id {
            OpeningId::Top(_) => "top",
            OpeningId::Bottom(_) => "bottom",
        };
        format!("{side} {} u{}", facts.speaker().as_str(), facts.utterance())
    };
    let mut rows: Vec<String> = overlaps
        .regions()
        .iter()
        .map(|region| match region {
            Region::Closed(ClosedRegion::Top { begin, end }) => format!(
                "closed {} at u{}",
                opening(OpeningId::Top(*begin)),
                end.facts().utterance()
            ),
            Region::Closed(ClosedRegion::Bottom { begin, end }) => format!(
                "closed {} at u{}",
                opening(OpeningId::Bottom(*begin)),
                end.facts().utterance()
            ),
            Region::OnsetOnly(id) => format!("onset_only {}", opening(*id)),
        })
        .collect();
    rows.extend(overlaps.stray_ends().iter().map(|stray| {
        let side = match stray.end() {
            Closing::Top(_) => "top",
            Closing::Bottom(_) => "bottom",
        };
        let facts = stray.end().facts();
        let fault = match stray.fault() {
            EndFault::MissingIndex(RequiredCloseIndex::Unique { index, .. }) => {
                format!("missing_index {}", index.get())
            }
            EndFault::MissingIndex(RequiredCloseIndex::Ambiguous) => {
                "missing_index ambiguous".into()
            }
            other @ (EndFault::NoOpenRegion
            | EndFault::WrongSide { .. }
            | EndFault::WrongIndex { .. }) => other.as_str().into(),
        };
        format!(
            "stray {side} {} u{} {fault}",
            facts.speaker().as_str(),
            facts.utterance()
        )
    }));
    rows
}

/// The relation of `lines`, after checking its exact diagnostics (codes with
/// multiplicity, in order) and that each overlap diagnostic points at a
/// marker.
fn relation(lines: &[(&str, &str)], codes: &[&str]) -> Result<FileOverlaps, TestError> {
    relation_in_source(&Dialogue { lines }.source(), codes)
}

fn relation_in_source(source: &str, codes: &[&str]) -> Result<FileOverlaps, TestError> {
    let fixture = reviewed_fixture(source, Rules::Default)?;
    let reported: Vec<&str> = fixture
        .diagnostics()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect();
    assert_eq!(reported, codes, "diagnostics of {source:?}");
    for diagnostic in fixture.diagnostics() {
        let span = diagnostic.location.span().expect("located diagnostic");
        let text = &fixture.source()[span.start()..span.end()];
        assert!(
            text.starts_with(['\u{2308}', '\u{2309}', '\u{230A}', '\u{230B}']),
            "{} points at {text:?}, not at its marker",
            diagnostic.code.as_str()
        );
    }
    // A dialogue whose parse recorded no recovery is an editable file; the
    // relation is built over that file.
    let file = fixture
        .into_uncomputed_document()
        .into_editable()
        .map_err(|recovered| TestError::Failure(format!("{source:?}: {recovered}")))?;
    Ok(FileOverlaps::of(&file))
}

/// Guards: every evidence, preference and unresolved reason of the opening
///   matching rule (bounded unnumbered reach, numbered reach until reuse,
///   turns as sources, own-turn stop, 1:N),
///   the census corrections pinned while measuring (a turn split over two
///   utterances is one source; the look-back passes the bottom speaker's own
///   current turn; a repeated floor mark is its own reason), and the codes:
///   E347 for indexed, W347 for unindexed, each at the marker.
/// Kind: policy
/// Not a type: side-typed ids make a bottom answering a bottom unrepresentable;
///   an active indexed turn rules out candidates retired by reuse. Actual CHAT
///   still determines which speaker reused the index and which earlier or
///   later opening each bottom can answer. Authored distance distinguishes a pair
///   at the limit, an out-of-reach partner and a marker beyond the diagnostic window.
///   Authored turn and marker order also determine which candidates survive the
///   earlier-turn cutoff, and whether a distant bottom is from a different speaker.
/// State: committed CHAT files supply the exact source for proposals and reach.
/// Concurrency: only shared immutable input files. Each fixture has its own parser and findings.
#[test]
fn each_opening_settles_or_states_its_reason() -> Result<(), TestError> {
    let rows: [Row<'_>; 15] = [
        (
            "one top, one answer",
            &[
                ("CHI", "\u{2308} a \u{2309} ."),
                ("MOT", "\u{230A} x \u{230B} ."),
            ],
            &[],
            &["T CHI u0 settled", "B MOT u1 -> T#0 sole_turn_next_open"],
        ),
        (
            "a second speaker answers the same onset (1:N)",
            &[
                ("CHI", "\u{2308} a \u{2309} ."),
                ("MOT", "\u{230A} x \u{230B} ."),
                ("EXP", "\u{230A} y \u{230B} ."),
            ],
            &[],
            &[
                "T CHI u0 settled",
                "B MOT u1 -> T#0 sole_turn_next_open",
                "B EXP u2 -> T#0 further_answer_in_sole_turn",
            ],
        ),
        (
            "indices keep two sets apart",
            &[
                ("CHI", "\u{2308} a \u{2309} \u{2308}2 b \u{2309}2 ."),
                ("MOT", "\u{230A} x \u{230B} \u{230A}2 y \u{230B}2 ."),
            ],
            &[],
            &[
                "T CHI u0 settled",
                "T CHI u0 settled",
                "B MOT u1 -> T#0 sole_turn_next_open",
                "B MOT u1 -> T#1 indexed",
            ],
        ),
        (
            "a turn split over two utterances is one source",
            &[
                ("CHI", "\u{2308} a \u{2309} ."),
                ("CHI", "\u{2308} b \u{2309} ."),
                ("MOT", "\u{230A} x \u{230B} \u{230A} y \u{230B} ."),
            ],
            &[],
            &[
                "T CHI u0 settled",
                "T CHI u1 settled",
                "B MOT u2 -> T#0 sole_turn_next_open",
                "B MOT u2 -> T#1 sole_turn_next_open",
            ],
        ),
        (
            "two open turns in reach leave the bottom and both tops ambiguous",
            &[
                ("CHI", "\u{2308} a \u{2309} ."),
                ("MOT", "\u{2308} b \u{2309} ."),
                ("EXP", "\u{230A} x \u{230B} ."),
            ],
            &["W347", "W347", "W347"],
            &[
                "T CHI u0 ambiguous",
                "T MOT u1 ambiguous",
                "B EXP u2 ambiguous",
            ],
        ),
        (
            "a second floor mark for one onset repeats",
            &[
                ("CHI", "\u{2308} a \u{2309} ."),
                ("MOT", "\u{230A} x \u{230B} ."),
                ("MOT", "\u{230A} y \u{230B} ."),
            ],
            &["W347"],
            &[
                "T CHI u0 settled",
                "B MOT u1 -> T#0 sole_turn_next_open",
                "B MOT u2 repeated",
            ],
        ),
        (
            "a speaker does not answer their own top",
            &[
                ("CHI", "\u{2308} a \u{2309} ."),
                ("CHI", "\u{230A} b \u{230B} ."),
            ],
            &["W347", "W347"],
            &["T CHI u0 same_speaker", "B CHI u1 same_speaker"],
        ),
        (
            "the bottom speaker's own earlier turn stops an unindexed look-back",
            &[
                ("CHI", "\u{2308} a \u{2309} ."),
                ("MOT", "okay ."),
                ("CHI", "more ."),
                ("MOT", "\u{230A} x \u{230B} ."),
            ],
            &["W347", "W347"],
            &["T CHI u0 ambiguous", "B MOT u3 out_of_reach"],
        ),
        (
            "an index is its own evidence and is not stopped",
            &[
                ("CHI", "\u{2308}2 a \u{2309}2 ."),
                ("MOT", "okay ."),
                ("CHI", "more ."),
                ("MOT", "\u{230A}2 x \u{230B}2 ."),
            ],
            &[],
            &["T CHI u0 settled", "B MOT u3 -> T#0 indexed"],
        ),
        (
            "the look-back passes the bottom speaker's own current turn",
            &[
                ("CHI", "\u{2308} a \u{2309} ."),
                ("MOT", "stop it ."),
                ("MOT", "\u{230A} x \u{230B} ."),
            ],
            &[],
            &["T CHI u0 settled", "B MOT u2 -> T#0 sole_turn_next_open"],
        ),
        (
            "an own earlier line carrying bottom marks continues the answer",
            &[
                ("CHI", "\u{2308} a \u{2309} \u{2308} b \u{2309} ."),
                ("MOT", "\u{230A} x \u{230B} ."),
                ("CHI", "more ."),
                ("MOT", "\u{230A} y \u{230B} ."),
            ],
            &[],
            &[
                "T CHI u0 settled",
                "T CHI u0 settled",
                "B MOT u1 -> T#0 sole_turn_next_open",
                "B MOT u3 -> T#1 sole_turn_next_open",
            ],
        ),
        (
            "a top with nothing after it",
            &[("CHI", "\u{2308} a \u{2309} ."), ("MOT", "hi .")],
            &["W347"],
            &["T CHI u0 no_partner"],
        ),
        (
            "a bottom with nothing before it",
            &[("CHI", "hi ."), ("MOT", "\u{230A} x \u{230B} .")],
            &["W347"],
            &["B MOT u1 no_partner"],
        ),
        (
            "different indices do not pair, and the index makes it an error",
            &[
                ("CHI", "\u{2308}2 a \u{2309}2 ."),
                ("MOT", "\u{230A}3 x \u{230B}3 ."),
            ],
            &["E347", "E347"],
            &["T CHI u0 no_partner", "B MOT u1 no_partner"],
        ),
        (
            "an indexed top loses its sibling's answer",
            &[
                ("CHI", "\u{2308}2 a \u{2309}2 and \u{2308}2 b \u{2309}2 ."),
                ("MOT", "\u{230A}2 x \u{230B}2 and y ."),
            ],
            &["E347"],
            &[
                "T CHI u0 settled",
                "T CHI u0 ambiguous",
                "B MOT u1 -> T#0 indexed",
            ],
        ),
    ];
    for (name, lines, codes, expected) in rows {
        let overlaps = relation(lines, codes)?;
        assert_eq!(openings(&overlaps), expected, "{name}");
    }
    type AuthoredRow = (
        &'static str,
        &'static [&'static str],
        &'static [&'static str],
    );
    let authored: &[AuthoredRow] = &[
        (
            "rules/W347/skip-answered-top.cha",
            &[],
            &[
                "T CHI u2 settled",
                "T CHI u2 proposed",
                "B MOT u3 -> T#0 sole_turn_next_open",
                "B FAT u4 -> T#1 skip_answered_top",
            ],
        ),
        (
            "rules/W347/only-turn-with-an-open-top.cha",
            &[],
            &[
                "T CHI u2 settled",
                "B MOT u3 -> T#0 sole_turn_next_open",
                "T MOT u4 proposed",
                "B FAT u5 -> T#1 only_turn_with_open_top",
            ],
        ),
        (
            "rules/W347/further-answer-to-nearest-turn.cha",
            &[],
            &[
                "T CHI u2 settled",
                "B MOT u3 -> T#0 sole_turn_next_open",
                "T MOT u4 settled",
                "B CHI u5 -> T#1 sole_turn_next_open",
                "B FAT u6 -> T#1 further_answer_to_nearest_turn",
            ],
        ),
        (
            "rules/W347/unindexed-openings-30-utterances-apart.cha",
            &[],
            &["T CHI u0 settled", "B MOT u30 -> T#0 sole_turn_next_open"],
        ),
        (
            "rules/W347/unindexed-openings-31-utterances-apart.cha",
            &["W347", "W347"],
            &["T CHI u0 out_of_reach", "B MOT u31 out_of_reach"],
        ),
        (
            "rules/W347/unindexed-openings-61-utterances-apart.cha",
            &["W347", "W347"],
            &["T CHI u0 no_partner", "B MOT u61 no_partner"],
        ),
        (
            "rules/W347/a-near-top-after-the-answering-speakers-earlier-turn.cha",
            &["W347"],
            &[
                "T CHI u0 ambiguous",
                "T CHI u2 settled",
                "B MOT u3 -> T#1 sole_turn_next_open",
            ],
        ),
        (
            "rules/W347/unindexed-top-beside-an-answered-numbered-top.cha",
            &["W347"],
            &[
                "T CHI u0 no_partner",
                "T CHI u0 settled",
                "B MOT u1 -> T#1 indexed",
            ],
        ),
        (
            "rules/W347/same-speaker-unindexed-openings-beyond-reach.cha",
            &["W347", "W347"],
            &["T CHI u0 no_partner", "B CHI u31 no_partner"],
        ),
        (
            "rules/E347/indexed-openings-31-utterances-apart.cha",
            &[],
            &["T CHI u0 settled", "B MOT u31 -> T#0 indexed"],
        ),
        (
            "rules/E347/reused-index-blocks-earlier-speaker.cha",
            &["E347", "E347", "E347", "E347"],
            &[
                "T CHI u0 same_speaker",
                "B CHI u1 same_speaker",
                "T MOT u2 settled",
                "B MOT u3 same_speaker",
                "B FAT u4 -> T#1 indexed",
                "B FAT u5 repeated",
            ],
        ),
    ];
    for &(path, codes, expected) in authored {
        let overlaps = relation_in_source(&spec_example(path), codes)?;
        assert_eq!(openings(&overlaps), expected, "{path}");
    }
    Ok(())
}

/// Guards: the closing rule per speaker across utterances: a region closes on
///   the speaker's later line; the bare slot and exact numbered openings
///   close independently; an unclosed or superseded region is legal;
///   an unmatched close reports E348 with its exact refusal evidence.
/// Kind: policy
/// Not a type: Side-specific opening inventories and their matched ids
///   exclude cross-side closure. The authored chronology still determines
///   which opening a number addresses, whether a bare close is ambiguous,
///   and which later explicit closes may consume the retained openings.
/// State: a committed CHAT file supplies the superseded opening and its two answers.
/// Concurrency: fixtures read immutable source with independent parsers and findings.
#[test]
fn each_end_closes_a_region_or_states_its_fault() -> Result<(), TestError> {
    let answer = ("MOT", "\u{230A} x \u{230B} .");
    let rows: [Row<'_>; 5] = [
        (
            "a region closes on the speaker's next line",
            &[("CHI", "\u{2308} a ."), answer, ("CHI", "b \u{2309} .")],
            &[],
            &["closed top CHI u0 at u2", "closed bottom MOT u1 at u1"],
        ),
        (
            "an unclosed region is onset-only and legal",
            &[("CHI", "\u{2308} a ."), ("MOT", "\u{230A} x .")],
            &[],
            &["onset_only top CHI u0", "onset_only bottom MOT u1"],
        ),
        (
            "an end with nothing of its side open",
            &[
                ("CHI", "\u{2308} a \u{2309} ."),
                ("MOT", "\u{230A} x \u{230B} \u{2309} ."),
            ],
            &["E348"],
            &[
                "closed top CHI u0 at u0",
                "closed bottom MOT u1 at u1",
                "stray top MOT u1 no_open_region",
            ],
        ),
        (
            "a top region met by a bottom end",
            &[("CHI", "\u{2308} a \u{230B} ."), answer],
            &["E348"],
            &[
                "onset_only top CHI u0",
                "closed bottom MOT u1 at u1",
                "stray bottom CHI u0 wrong_side",
            ],
        ),
        (
            "an indexed end meeting another index",
            &[
                ("CHI", "\u{2308}2 a \u{2309}3 ."),
                ("MOT", "\u{230A}2 x \u{230B}2 ."),
            ],
            &["E348"],
            &[
                "onset_only top CHI u0",
                "closed bottom MOT u1 at u1",
                "stray top CHI u0 wrong_index",
            ],
        ),
    ];
    for (name, lines, codes, expected) in rows {
        let overlaps = relation(lines, codes)?;
        assert_eq!(closings(&overlaps), expected, "{name}");
    }
    for (path, codes, expected) in [
        (
            "rules/E348/a-bare-end-needs-the-opening-index.cha",
            &["E348", "E348"][..],
            &[
                "onset_only top CHI u0",
                "onset_only bottom MOT u1",
                "stray top CHI u0 missing_index 2",
                "stray bottom MOT u1 missing_index 2",
            ][..],
        ),
        (
            "rules/E348/a-bare-end-closes-an-unnumbered-opening.cha",
            &[][..],
            &[
                "closed top CHI u0 at u0",
                "closed top CHI u0 at u2",
                "closed bottom MOT u1 at u1",
                "closed bottom MOT u1 at u3",
            ][..],
        ),
        (
            "rules/E348/a-bare-end-cannot-choose-a-number.cha",
            &["E348"][..],
            &[
                "closed top CHI u0 at u2",
                "closed top CHI u0 at u0",
                "closed bottom MOT u1 at u3",
                "closed bottom MOT u1 at u1",
                "stray top CHI u0 missing_index ambiguous",
            ][..],
        ),
    ] {
        let overlaps = relation_in_source(&spec_example(path), codes)?;
        assert_eq!(closings(&overlaps), expected, "{path}");
    }
    let source = spec_example("rules/W347/opening-supersedes-an-onset.cha");
    let overlaps = relation_in_source(&source, &[])?;
    assert_eq!(
        closings(&overlaps),
        [
            "onset_only top CHI u2",
            "closed top CHI u2 at u2",
            "closed bottom MOT u3 at u3",
            "closed bottom MOT u3 at u3",
        ]
    );
    Ok(())
}
