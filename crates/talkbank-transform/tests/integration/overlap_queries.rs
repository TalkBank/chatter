//! The overlap queries converters ask: how Chatter pairs a file with
//! proposed indices, the byte-exact splice of those indices, and the spoken
//! content of a region. Every input is authored minimal CHAT.

use talkbank_model::model::overlaps::{
    BottomStatus, IndexProposals, OpeningId, OverlapFinding, OverlapQuery, PairingEvidence,
    ProposalError, RegionExtent, RegionItem, StrictRule, TopStatus, UnresolvedBottom,
};
use talkbank_model::model::{OverlapIndex, TranscriptName};
use talkbank_model::{ErrorCode, NullErrorSink};
use talkbank_parser::TreeSitterParser;
use talkbank_transform::overlap_indices::{OverlapSpliceError, splice_overlap_indices};
use talkbank_transform::{AdmittedSourceChat, parse_source_with_parser};

// Test state authored-constants: every transcript is a compiled-in constant
// parsed by the test itself; nothing is read from or written to disk.

// Test concurrency own-parse: each test builds its own parser, parse and
// query; nothing is shared between tests.

/// A transcript with the three speakers the fixtures use and these main tiers.
fn transcript(tiers: &[&str]) -> String {
    let mut text = String::from(
        "@UTF8\n@Begin\n@Languages:\teng\n\
         @Participants:\tCHI Target_Child, MOT Mother, FAT Father\n\
         @ID:\teng|corpus|CHI|||||Target_Child|||\n\
         @ID:\teng|corpus|MOT|||||Mother|||\n\
         @ID:\teng|corpus|FAT|||||Father|||\n",
    );
    for tier in tiers {
        text.push_str(tier);
        text.push('\n');
    }
    text.push_str("@End\n");
    text
}

/// The ambiguous fixture: CHI's bottom could answer MOT's or FAT's top.
const AMBIGUOUS: [&str; 3] = ["*MOT:\t⌈ one ⌉ .", "*FAT:\t⌈ two ⌉ .", "*CHI:\t⌊ three ⌋ ."];

/// Parse and fully validate a fixture that must be admitted.
fn admit(source: &str) -> AdmittedSourceChat<'_> {
    let parser = TreeSitterParser::new().expect("parser");
    parse_source_with_parser(&parser, source)
        .admit(TranscriptName::Anonymous, &NullErrorSink)
        .expect("the fixture is admitted")
}

/// The ids of a relation's openings, tops then bottoms, in document order
/// within each side.
fn top(query: &OverlapQuery<'_>, position: usize) -> OpeningId {
    OpeningId::Top(query.overlaps().top_ids().nth(position).expect("top"))
}

fn bottom(query: &OverlapQuery<'_>, position: usize) -> OpeningId {
    OpeningId::Bottom(query.overlaps().bottom_ids().nth(position).expect("bottom"))
}

/// The codes the findings of a relation carry, in report order.
fn codes<'a>(findings: impl Iterator<Item = OverlapFinding<'a>>) -> Vec<ErrorCode> {
    findings.map(|finding| finding.code()).collect()
}

/// Guards: An unindexed set the matching rule leaves one choice about is settled, needs no
///   index, and the query with no proposal reports the relation validation judges.
/// Kind: contract
/// Not a type: Which bottom answers which top is decided by the matching rule over the
///   authored turns; the query must reach that rule through the code validation runs.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn a_set_the_rule_settles_needs_no_index() {
    let source = transcript(&["*MOT:\tI ⌈ want ⌉ it .", "*CHI:\t⌊ no ⌋ ."]);
    let admitted = admit(&source);
    let query = OverlapQuery::of(admitted.document());
    assert!(query.overlaps().unsettled_unindexed().is_empty());
    let answer = IndexProposals::none(&query).pair();
    assert_eq!(answer.overlaps(), query.overlaps());
    assert!(codes(answer.findings()).is_empty());
    match answer
        .overlaps()
        .top(query.overlaps().top_ids().next().expect("top"))
        .status()
    {
        TopStatus::Settled(set) => {
            assert_eq!(set.answers().len(), 1);
            assert_eq!(
                set.answers().first().evidence(),
                PairingEvidence::Rule(StrictRule::SoleTurnNextOpen)
            );
        }
        other @ (TopStatus::Proposed(_) | TopStatus::Unresolved(_)) => {
            panic!("expected a settled set, got {other:?}")
        }
    }
}

/// Guards: A bottom that could answer two turns is ambiguous without an index, and an index
///   proposed on it and on the intended top settles it on that top.
/// Kind: contract
/// Not a type: Ambiguity depends on the authored turn order; the settled answer must be the
///   one the indexed matching produces when those digits are written.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn a_proposed_index_settles_an_ambiguous_bottom() {
    let source = transcript(&AMBIGUOUS);
    let admitted = admit(&source);
    let query = OverlapQuery::of(admitted.document());
    let (mot, chi) = (top(&query, 0), bottom(&query, 0));
    assert!(query.overlaps().unsettled_unindexed().contains(&chi));
    let OpeningId::Bottom(chi_id) = chi else {
        unreachable!("a bottom id")
    };
    assert!(matches!(
        query.overlaps().bottom(chi_id).status(),
        BottomStatus::Unresolved(UnresolvedBottom::Ambiguous { .. })
    ));

    let two = OverlapIndex::FIRST;
    let proposals = IndexProposals::new(&query, [(mot, two), (chi, two)]).expect("proposals");
    let answer = proposals.pair();
    let OpeningId::Top(mot_id) = mot else {
        unreachable!("a top id")
    };
    assert_eq!(
        answer.overlaps().bottom(chi_id).status(),
        &BottomStatus::Settled {
            top: mot_id,
            evidence: PairingEvidence::Indexed(two),
        }
    );
    assert!(!codes(answer.findings()).iter().any(|code| matches!(
        code,
        ErrorCode::UnbalancedOverlap | ErrorCode::StrayOverlapEnd
    )));
}

/// The valid file whose bare top region encloses a numbered one; numbering
/// the bare region with the same index breaks both pairing and closing.
const NESTED: [&str; 3] = [
    "*MOT:\t⌈ a ⌈2 b ⌉2 c ⌉ .",
    "*CHI:\t⌊ x ⌋ .",
    "*FAT:\t⌊2 y ⌋2 .",
];

/// Guards: A proposal that would leave an indexed top unanswered and an end closing nothing
///   is reported as E347 and E348, and an opening that already has an index is refused.
/// Kind: contract
/// Not a type: The findings arise from the interaction of the proposed digit with digits
///   already written; only the real pairing and closing over the authored file decide them.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn a_proposal_that_breaks_pairing_reports_its_findings() {
    let source = transcript(&NESTED);
    let admitted = admit(&source);
    let query = OverlapQuery::of(admitted.document());
    let two = OverlapIndex::FIRST;
    let answer = IndexProposals::new(&query, [(top(&query, 0), two), (bottom(&query, 0), two)])
        .expect("proposals")
        .pair();
    let found = codes(answer.findings());
    assert!(found.contains(&ErrorCode::UnbalancedOverlap), "{found:?}");
    assert!(found.contains(&ErrorCode::StrayOverlapEnd), "{found:?}");

    assert_eq!(
        IndexProposals::new(&query, [(top(&query, 1), two)]).map(|_| ()),
        Err(ProposalError::AlreadyIndexed {
            opening: top(&query, 1),
            index: two,
        })
    );
    assert_eq!(
        IndexProposals::new(&query, [(top(&query, 0), two), (top(&query, 0), two)]).map(|_| ()),
        Err(ProposalError::Duplicate(top(&query, 0)))
    );
}

/// Guards: Writing proposed indices changes only the bytes after each proposed mark and its
///   region's end, the result is admitted, and its relation pairs as the answer said.
/// Kind: contract
/// Not a type: The splice engine checks the untouched bytes; that the digits land after the
///   right glyphs of a real parse, and that readmission settles the set, needs the real
///   parser and validator over authored bytes.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn the_splice_inserts_only_the_digits() {
    let source = transcript(&AMBIGUOUS);
    let admitted = admit(&source);
    let query = OverlapQuery::of(admitted.document());
    let two = OverlapIndex::FIRST;
    let (mot, chi) = (top(&query, 0), bottom(&query, 0));
    let proposals = IndexProposals::new(&query, [(mot, two), (chi, two)]).expect("proposals");
    let answer = proposals.pair();
    let parser = TreeSitterParser::new().expect("parser");
    let spliced = splice_overlap_indices(
        &admitted,
        &proposals,
        &parser,
        TranscriptName::Anonymous,
        &NullErrorSink,
    )
    .expect("the spliced transcript is admitted");
    assert_eq!(
        spliced.admitted().source(),
        transcript(&[
            "*MOT:\t⌈2 one ⌉2 .",
            "*FAT:\t⌈ two ⌉ .",
            "*CHI:\t⌊2 three ⌋2 ."
        ])
    );
    let OpeningId::Bottom(chi_id) = chi else {
        unreachable!("a bottom id")
    };
    assert_eq!(
        spliced.overlaps().bottom(chi_id).status(),
        answer.overlaps().bottom(chi_id).status()
    );
}

/// Guards: The splice refuses proposals made for another transcript and proposals whose
///   written result is not admitted, and a proposal naming no opening of the file is
///   refused before any splice.
/// Kind: boundary
/// Not a type: Proposals are bound to their query by reference, but the admitted transcript
///   handed to the splice is a separate value; and only readmission of the real bytes shows
///   that the proposed digits break pairing.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn the_splice_refuses_foreign_and_breaking_proposals() {
    let source = transcript(&NESTED);
    let (first, second) = (admit(&source), admit(&source));
    let query = OverlapQuery::of(first.document());
    let two = OverlapIndex::FIRST;
    let proposals = IndexProposals::new(&query, [(top(&query, 0), two), (bottom(&query, 0), two)])
        .expect("proposals");
    let parser = TreeSitterParser::new().expect("parser");
    let splice = |admitted: &AdmittedSourceChat<'_>| {
        splice_overlap_indices(
            admitted,
            &proposals,
            &parser,
            TranscriptName::Anonymous,
            &NullErrorSink,
        )
    };
    assert!(matches!(
        splice(&second),
        Err(OverlapSpliceError::ForeignProposals)
    ));
    assert!(matches!(
        splice(&first),
        Err(OverlapSpliceError::Readmission(_))
    ));

    let simple_source = transcript(&AMBIGUOUS[..1]);
    let simple = admit(&simple_source);
    let simple_query = OverlapQuery::of(simple.document());
    assert_eq!(
        IndexProposals::new(&simple_query, [(top(&query, 1), two)]).map(|_| ()),
        Err(ProposalError::UnknownOpening(top(&query, 1)))
    );
}

/// A region item as the words a converter compares: a word's cleaned text,
/// an event's description after `&=`.
fn spoken(item: &RegionItem<'_>) -> String {
    match item {
        RegionItem::Word(word) => word.cleaned_text().to_owned(),
        RegionItem::Event(event) => format!("&={}", event.event_type),
        RegionItem::OtherSpokenEvent(event) => format!("&*{event:?}"),
    }
}

/// Guards: A closed region holds the words from its opening mark to its closing mark,
///   including a word the opening mark sits inside; an onset-only region holds the words
///   and events to its utterance's end.
/// Kind: contract
/// Not a type: Which model words fall between two marks is decided by the marks' places
///   in the authored utterances, found by the walk the relation counts them in.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn region_content_reads_closed_and_onset_only_regions() {
    let source = transcript(&[
        "*MOT:\tthe butt⌈er is ⌉ here .",
        "*CHI:\t⌊ no &=laughs way .",
    ]);
    let admitted = admit(&source);
    let query = OverlapQuery::of(admitted.document());

    let closed = query
        .region_content(top(&query, 0))
        .expect("an opening of this file");
    assert_eq!(closed.extent(), RegionExtent::ClosingMark);
    let words: Vec<String> = closed.items().iter().map(spoken).collect();
    assert_eq!(words, ["butter", "is"]);

    let onset_only = query
        .region_content(bottom(&query, 0))
        .expect("an opening of this file");
    assert_eq!(onset_only.extent(), RegionExtent::UtteranceEnd);
    let words: Vec<String> = onset_only.items().iter().map(spoken).collect();
    assert_eq!(words, ["no", "&=laughs", "way"]);
}
