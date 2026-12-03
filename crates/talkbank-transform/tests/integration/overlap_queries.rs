//! The overlap queries converters ask: how Chatter pairs a file with
//! proposed indices, the byte-exact splice of those indices, and the spoken
//! content of a region. Every input is authored minimal CHAT.

use talkbank_model::model::overlaps::{
    AdmittedImplication, BottomStatus, CutPart, FileOverlaps, FindingMark, Implication,
    IndexProposals, OpeningId, OverlapDocument, OverlapFinding, OverlapQuery, PairingEvidence,
    ProposalError, ProposalMark, RegionExtent, RegionItem, SegmentEnd, SegmentItem, StrictRule,
    TopStatus, UnresolvedBottom,
};
use talkbank_model::model::{NonEmptyVec, OverlapIndex, SemanticEq, TranscriptName};
use talkbank_model::{ErrorCode, NullErrorSink};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::ParseProductTestExt;
use talkbank_transform::overlap_indices::{AdmittedOverlapQuery, splice_overlap_indices};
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
fn top<D: OverlapDocument + ?Sized>(query: &OverlapQuery<'_, D>, position: usize) -> OpeningId {
    OpeningId::Top(query.overlaps().top_ids().nth(position).expect("top"))
}

fn bottom<D: OverlapDocument + ?Sized>(query: &OverlapQuery<'_, D>, position: usize) -> OpeningId {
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
    assert!(query.overlaps().unsettled_unindexed().next().is_none());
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
///   proposed on it and on the intended top settles it on that top, soundly.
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
    assert!(
        query
            .overlaps()
            .unsettled_unindexed()
            .any(|opening| opening == chi)
    );
    let OpeningId::Bottom(chi_id) = chi else {
        unreachable!("a bottom id")
    };
    assert!(matches!(
        query.overlaps().bottom(chi_id).status(),
        BottomStatus::Unresolved(UnresolvedBottom::Ambiguous { .. })
    ));

    let two = OverlapIndex::FIRST;
    let sound = IndexProposals::new(&query, [(mot, two), (chi, two)])
        .expect("proposals")
        .pair()
        .sound()
        .expect("settling the set produces no E347 or E348");
    let OpeningId::Top(mot_id) = mot else {
        unreachable!("a top id")
    };
    assert_eq!(
        sound.overlaps().bottom(chi_id).status(),
        &BottomStatus::Settled {
            top: mot_id,
            evidence: PairingEvidence::Indexed(two),
        }
    );
}

/// The valid file whose bare top region encloses a numbered one; numbering
/// the bare region with the same index breaks both pairing and closing.
const NESTED: [&str; 3] = [
    "*MOT:\t⌈ a ⌈2 b ⌉2 c ⌉ .",
    "*CHI:\t⌊ x ⌋ .",
    "*FAT:\t⌊2 y ⌋2 .",
];

/// Guards: A proposal that would leave an indexed top unanswered and an end closing nothing
///   is unsound, naming E347 and E348, so it never reaches the splice; an opening that
///   already has an index, one proposed twice and an id naming no opening of the file are
///   refused before any pairing.
/// Kind: contract
/// Not a type: The findings arise from the interaction of the proposed digit with digits
///   already written; only the real pairing and closing over the authored file decide them.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn a_proposal_that_breaks_pairing_is_unsound() {
    let source = transcript(&NESTED);
    let admitted = admit(&source);
    let query = AdmittedOverlapQuery::of(&admitted);
    let two = OverlapIndex::FIRST;
    let unsound = IndexProposals::new(&query, [(top(&query, 0), two), (bottom(&query, 0), two)])
        .expect("proposals")
        .pair()
        .sound()
        .expect_err("the proposals break pairing and closing");
    let errors: Vec<_> = unsound.errors().map(|finding| finding.code()).collect();
    assert!(errors.contains(&ErrorCode::UnbalancedOverlap), "{errors:?}");
    assert!(errors.contains(&ErrorCode::StrayOverlapEnd), "{errors:?}");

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
    let simple_source = transcript(&AMBIGUOUS[..1]);
    let simple = admit(&simple_source);
    let simple_query = AdmittedOverlapQuery::of(&simple);
    assert_eq!(
        IndexProposals::new(&simple_query, [(top(&query, 1), two)]).map(|_| ()),
        Err(ProposalError::UnknownOpening(top(&query, 1)))
    );
}

/// Guards: An unsound answer names the proposal whose opening an E347 is on: a lone top
///   numbered by a proposal has no indexed answer, and the finding is attributed to that
///   proposal's opening mark, so withdrawing it leaves a sound answer.
/// Kind: contract
/// Not a type: Whether a numbered top finds an answer is decided by the matching rule over the
///   authored turns; the attribution must come from the marks the pairing wrote.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn an_unsound_answer_implicates_the_proposal_an_e347_is_on() {
    let source = transcript(&AMBIGUOUS[..1]);
    let admitted = admit(&source);
    let query = OverlapQuery::of(admitted.document());
    let two = OverlapIndex::FIRST;
    let mot = top(&query, 0);
    let unsound = IndexProposals::new(&query, [(mot, two)])
        .expect("proposals")
        .pair()
        .sound()
        .expect_err("a numbered top with no numbered answer");
    let attributed: Vec<_> = unsound
        .attributed_errors()
        .map(|(finding, mark)| (finding.code(), mark))
        .collect();
    assert_eq!(
        attributed,
        [(
            ErrorCode::UnbalancedOverlap,
            FindingMark::Proposed(ProposalMark::Opening(mot))
        )]
    );
    assert_eq!(
        unsound.implication(),
        Implication::Proposals(NonEmptyVec::new(mot, []))
    );
    // Withdrawing the implicated proposal leaves the file as written: sound.
    assert!(IndexProposals::none(&query).pair().sound().is_ok());
}

/// Guards: An unsound answer names the proposal whose closing digit makes an E348: numbering a
///   bare top region that encloses a numbered one gives its end the inner region's index, so
///   the inner end closes the inner region and the outer end closes nothing. The E348 is on
///   the end the proposal numbered and implicates that proposal; the E347 the same digit
///   causes on the written inner top is on a mark no proposal numbered and implicates none;
///   withdrawing every implicated proposal leaves no error.
/// Kind: contract
/// Not a type: Which end closes which region is decided by the closing rule over the authored
///   marks and the proposed digits; the attribution must come from the marks the pairing wrote.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn an_unsound_answer_implicates_the_proposal_whose_closing_digit_is_an_e348() {
    let source = transcript(&NESTED);
    let admitted = admit(&source);
    let query = AdmittedOverlapQuery::of(&admitted);
    let two = OverlapIndex::FIRST;
    let outer = top(&query, 0);
    let unsound = IndexProposals::new(&query, [(outer, two)])
        .expect("proposals")
        .pair()
        .sound()
        .expect_err("the outer end closes nothing");
    let attributed: Vec<_> = unsound
        .attributed_errors()
        .map(|(finding, mark)| (finding.code(), mark))
        .collect();
    // The inner top, numbered as written, loses its answer to the outer one
    // now that both carry the index: an E347 on a mark no proposal numbered.
    assert_eq!(
        attributed,
        [
            (ErrorCode::UnbalancedOverlap, FindingMark::Written),
            (
                ErrorCode::StrayOverlapEnd,
                FindingMark::Proposed(ProposalMark::Closing(outer))
            ),
        ]
    );
    // The query is over an admitted transcript, so the implication is the
    // admitted one: it has no `FileAsWritten` arm to reach.
    assert_eq!(
        unsound.implication(),
        AdmittedImplication::Proposals(NonEmptyVec::new(outer, []))
    );
    assert!(IndexProposals::none(&query).pair().sound().is_ok());
}

/// Guards: An unsound answer whose every error is on a written mark tells a converter whether
///   to stop or to withdraw: an E347 the file as written already has is the file's own
///   (`FileAsWritten`), while an E347 a proposed digit causes on a written top, with the
///   proposal's own marks sound, is a written mark the proposals broke (`WrittenMarkBroken`).
/// Kind: contract
/// Not a type: Whether an error at a written mark exists without the proposals is decided by
///   pairing the authored file twice, as written and with the digits; only the real matching
///   rule over the authored turns can answer it.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn an_error_on_a_written_mark_is_the_files_own_or_one_the_proposals_caused() {
    // As written, MOT's numbered top has no numbered answer: an E347 of the
    // file itself, which no proposal can repair.
    let parser = TreeSitterParser::new().expect("parser");
    let broken = parser
        .parse_chat_file(&transcript(&["*MOT:\t⌈2 one ⌉2 ."]))
        .expect_error_free();
    let query = OverlapQuery::of(broken.document());
    let unsound = IndexProposals::none(&query)
        .pair()
        .sound()
        .expect_err("the file as written has an E347");
    assert_eq!(unsound.implication(), Implication::FileAsWritten);

    // As written, the bare outer top is answered by CHI and the numbered
    // inner one by FAT. Numbering the outer one too lets FAT's numbered
    // bottom answer it instead: the proposal's own mark is resolved, and the
    // E347 falls on the written inner top.
    let source = transcript(&[
        "*MOT:\t⌈ a ⌈2 b ⌉2 c .",
        "*CHI:\t⌊ x ⌋ .",
        "*FAT:\t⌊2 y ⌋2 .",
    ]);
    let admitted = admit(&source);
    let query = AdmittedOverlapQuery::of(&admitted);
    let unsound = IndexProposals::new(&query, [(top(&query, 0), OverlapIndex::FIRST)])
        .expect("proposals")
        .pair()
        .sound()
        .expect_err("the numbered inner top loses its answer");
    let attributed: Vec<_> = unsound
        .attributed_errors()
        .map(|(finding, mark)| (finding.code(), mark))
        .collect();
    assert_eq!(
        attributed,
        [(ErrorCode::UnbalancedOverlap, FindingMark::Written)]
    );
    assert_eq!(
        unsound.implication(),
        AdmittedImplication::WrittenMarkBroken
    );
}

/// Guards: An E348 on a written end whose fault names an opening a proposal numbered is
///   tied to that proposal, so the answer implicates it instead of blaming the file: a bare
///   end whose only open region is the proposal's numbered one (MissingIndex with a unique
///   candidate), and a numbered end whose side's latest open region is the proposal's
///   (WrongIndex). Withdrawing the proposal leaves the file as written, wrong on its own.
/// Kind: contract
/// Not a type: Which opening an end's fault names is decided by the closing rule over the
///   authored marks and the proposed digit; the attribution must come from the pairing's own
///   map of proposed marks, over the real relation.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn an_e348_whose_fault_names_a_proposals_opening_implicates_it() {
    let parser = TreeSitterParser::new().expect("parser");
    let two = OverlapIndex::FIRST;
    // MOT's first top is onset-only as written (the second top takes the
    // bare slot, and the first end closes it); its last end closes nothing.
    // Numbering the first top 2 leaves that end bare with one numbered
    // candidate: MissingIndex. CHI's numbered bottom answers the numbered
    // top, so the E347 it has as written goes away.
    let missing = parser
        .parse_chat_file(&transcript(&[
            "*MOT:\t⌈ a ⌈ b ⌉ c ⌉ .",
            "*CHI:\t⌊2 x ⌋2 .",
            "*FAT:\t⌊ y ⌋ .",
        ]))
        .expect_error_free();
    // MOT's end carries an index its bare top does not: WrongIndex, with
    // the top as the latest open region, as written and once it is
    // numbered.
    let wrong = parser
        .parse_chat_file(&transcript(&["*MOT:\t⌈ a ⌉3 .", "*CHI:\t⌊2 x ⌋2 ."]))
        .expect_error_free();
    for file in [&missing, &wrong] {
        let query = OverlapQuery::of(file.document());
        let first = top(&query, 0);
        let unsound = IndexProposals::new(&query, [(first, two)])
            .expect("proposals")
            .pair()
            .sound()
            .expect_err("the written end closes nothing");
        let attributed: Vec<_> = unsound
            .attributed_errors()
            .map(|(finding, mark)| (finding.code(), mark))
            .collect();
        assert_eq!(
            attributed,
            [(
                ErrorCode::StrayOverlapEnd,
                FindingMark::NamesProposal(first)
            )]
        );
        assert_eq!(
            unsound.implication(),
            Implication::Proposals(NonEmptyVec::new(first, []))
        );
        let as_written = IndexProposals::none(&query)
            .pair()
            .sound()
            .expect_err("the file is wrong as written");
        assert_eq!(as_written.implication(), Implication::FileAsWritten);
    }
}

/// The ambiguous fixture with MOT's top inside a word, so the writers set a
/// point inside a word as well as standing ones.
const AMBIGUOUS_IN_A_WORD: [&str; 3] = [
    "*MOT:\tbutt⌈er one ⌉ .",
    "*FAT:\t⌈ two ⌉ .",
    "*CHI:\t⌊ three ⌋ .",
];

/// Guards: Applying a sound pairing to the model sets exactly the indices the splice writes
///   into the text, a point inside a word included: the applied file equals the spliced and
///   readmitted one, its relation as validation builds it is the pairing's, and it is valid.
/// Kind: contract
/// Not a type: The pairing borrows the queried file, so it cannot be applied to another; that
///   the mutable walk finds each planned point by the number the collection gave it is a
///   property of two walks over real content, checked here against the byte-exact splice and
///   the relation built again from the result.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn applying_a_sound_pairing_sets_the_indices_the_splice_writes() {
    let source = transcript(&AMBIGUOUS_IN_A_WORD);
    let admitted = admit(&source);
    let two = OverlapIndex::FIRST;

    let query = OverlapQuery::of(admitted.document());
    let (mot, chi) = (top(&query, 0), bottom(&query, 0));
    let applied = IndexProposals::new(&query, [(mot, two), (chi, two)])
        .expect("proposals")
        .pair()
        .sound()
        .expect("the proposals settle the set")
        .apply()
        .expect("the writer reaches every planned point");
    assert_eq!(&FileOverlaps::of(applied.file()), applied.overlaps());

    let admitted_query = AdmittedOverlapQuery::of(&admitted);
    let pairing = IndexProposals::new(&admitted_query, [(mot, two), (chi, two)])
        .expect("proposals")
        .pair()
        .sound()
        .expect("the proposals settle the set");
    let parser = TreeSitterParser::new().expect("parser");
    let spliced =
        splice_overlap_indices(pairing, &parser, TranscriptName::Anonymous, &NullErrorSink)
            .expect("the spliced transcript is admitted");
    assert!(applied.file().semantic_eq(spliced.admitted().document()));

    applied
        .into_file()
        .validate_construction(
            talkbank_model::RuleSelection::new(),
            &NullErrorSink,
            TranscriptName::Anonymous,
        )
        .expect("the applied file is valid");
}

/// Guards: Writing a sound pairing changes only the bytes after each proposed mark and its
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
    let query = AdmittedOverlapQuery::of(&admitted);
    let two = OverlapIndex::FIRST;
    let (mot, chi) = (top(&query, 0), bottom(&query, 0));
    let pairing = IndexProposals::new(&query, [(mot, two), (chi, two)])
        .expect("proposals")
        .pair()
        .sound()
        .expect("the proposals settle the set without an error");
    let OpeningId::Bottom(chi_id) = chi else {
        unreachable!("a bottom id")
    };
    let answered = pairing.overlaps().bottom(chi_id).status().clone();
    let parser = TreeSitterParser::new().expect("parser");
    let spliced =
        splice_overlap_indices(pairing, &parser, TranscriptName::Anonymous, &NullErrorSink)
            .expect("the spliced transcript is admitted");
    assert_eq!(
        spliced.admitted().source(),
        transcript(&[
            "*MOT:\t⌈2 one ⌉2 .",
            "*FAT:\t⌈ two ⌉ .",
            "*CHI:\t⌊2 three ⌋2 ."
        ])
    );
    assert_eq!(spliced.overlaps().bottom(chi_id).status(), &answered);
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
// ANCHOR: book_region_content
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
// ANCHOR_END: book_region_content

/// A segment item as text: a word's cleaned text, a cut word's part with its
/// side, an event's description after `&=`, and a marker's label.
fn segment_text(item: &SegmentItem<'_>) -> String {
    match item {
        SegmentItem::Word(word) => word.cleaned_text().to_owned(),
        SegmentItem::PartialWord(part) => {
            let side = match part.part() {
                CutPart::Head => "head",
                CutPart::Middle => "middle",
                CutPart::Tail => "tail",
            };
            format!("{side}:{}", part.text())
        }
        SegmentItem::Event(event) => format!("&={}", event.event_type),
        SegmentItem::OtherSpokenEvent(event) => format!("&*{event:?}"),
        SegmentItem::LongFeatureBegin(marker) => format!("l{{{}", marker.label),
        SegmentItem::LongFeatureEnd(marker) => format!("l}}{}", marker.label),
        SegmentItem::NonvocalBegin(marker) => format!("n{{{}", marker.label),
        SegmentItem::NonvocalEnd(marker) => format!("n}}{}", marker.label),
        SegmentItem::NonvocalSimple(marker) => format!("n{{{}}}", marker.label),
    }
}

/// The segment after `opening` as text, with where it ends.
fn segment<D: OverlapDocument + ?Sized>(
    query: &OverlapQuery<'_, D>,
    opening: OpeningId,
) -> (SegmentEnd, Vec<String>) {
    let segment = query
        .segment_after(opening)
        .expect("an opening of this file");
    (
        segment.end(),
        segment.items().iter().map(segment_text).collect(),
    )
}

/// Guards: A point segment runs from its opening to the next overlap point of any kind in
///   the utterance, or to the utterance end, and a word a point cuts contributes only its
///   part on the segment's side, spelled as the word's cleaned text spells it (a shortened
///   sound restored).
/// Kind: contract
/// Not a type: Where each point falls among a word's letters, and which point comes next,
///   is a fact of the authored utterances; the reader's answer on them is the evidence.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
// ANCHOR: book_segment_after
fn segment_after_stops_at_the_next_point_and_cuts_words_at_points() {
    let source = transcript(&[
        "*MOT:	we probab⌈ly can ⌉ go .",
        "*CHI:	⌊ no ⌋ .",
        "*MOT:	⌈ we (be)cau⌉se so .",
        "*CHI:	⌊ yes ⌋ .",
        "*MOT:	the butt⌈er⌉ is here .",
        "*CHI:	⌊ oh ⌋ .",
        "*MOT:	⌈ no &=laughs way .",
        "*CHI:	⌊ sure ⌋ .",
    ]);
    let admitted = admit(&source);
    let query = OverlapQuery::of(admitted.document());

    // The opening cuts `probably`: its tail, then whole words to `⌉`.
    assert_eq!(
        segment(&query, top(&query, 0)),
        (
            SegmentEnd::NextPoint,
            vec!["tail:ly".to_owned(), "can".to_owned()]
        )
    );
    // The next point cuts `(be)cause`: its head, the shortened sound restored.
    assert_eq!(
        segment(&query, top(&query, 1)),
        (
            SegmentEnd::NextPoint,
            vec!["we".to_owned(), "head:becau".to_owned()]
        )
    );
    // Both points inside one word: the part between them.
    assert_eq!(
        segment(&query, top(&query, 2)),
        (SegmentEnd::NextPoint, vec!["middle:er".to_owned()])
    );
    // No point after the opening: to the utterance end, events included.
    assert_eq!(
        segment(&query, top(&query, 3)),
        (
            SegmentEnd::UtteranceEnd,
            vec!["no".to_owned(), "&=laughs".to_owned(), "way".to_owned()]
        )
    );
    // A bottom's segment stops at its closing point like any other.
    assert_eq!(
        segment(&query, bottom(&query, 0)),
        (SegmentEnd::NextPoint, vec!["no".to_owned()])
    );
}
// ANCHOR_END: book_segment_after

/// Guards: After the second of two points side by side inside a word (`hap⌋⌊py`) the
///   segment holds the word's tail, the first point's segment stops at the word's head, and
///   long-feature and nonvocal markers come through with their labels.
/// Kind: contract
/// Not a type: Which part of a word lies after which point, and which markers fall in a
///   segment, are facts of the authored utterances.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn segment_after_cuts_after_adjacent_points_and_keeps_feature_and_nonvocal_labels() {
    let source = transcript(&[
        "*MOT:	⌈ so ⌉ and ⌈2 &{l=SING happy &}l=SING ⌉2 .",
        "*CHI:	⌊ we hap⌋⌊2py &{n=WHISTLE} ⌋2 .",
    ]);
    let admitted = admit(&source);
    let query = OverlapQuery::of(admitted.document());

    assert_eq!(
        segment(&query, top(&query, 1)),
        (
            SegmentEnd::NextPoint,
            vec!["l{SING".to_owned(), "happy".to_owned(), "l}SING".to_owned()]
        )
    );
    // After `⌊2` inside `hap⌋⌊2py`: the tail, then the nonvocal marker.
    assert_eq!(
        segment(&query, bottom(&query, 1)),
        (
            SegmentEnd::NextPoint,
            vec!["tail:py".to_owned(), "n{WHISTLE}".to_owned()]
        )
    );
    // The first bottom's segment stops at `⌋` inside the same word.
    assert_eq!(
        segment(&query, bottom(&query, 0)),
        (
            SegmentEnd::NextPoint,
            vec!["we".to_owned(), "head:hap".to_owned()]
        )
    );
}

/// Guards: A point at a word's edge leaves an empty part, which is skipped (`so⌈`); a part
///   holding all of a word but its points is the whole word (`⌈hello⌉`); a point in a
///   replaced word cuts the spoken word, never the replacement; and an opening directly
///   followed by another point gives an empty segment that ends at that point.
/// Kind: contract
/// Not a type: Where points sit in the authored words, and what a replacement says, are
///   facts of the authored utterances.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn segment_after_skips_empty_parts_and_reads_whole_and_replaced_words() {
    let source = transcript(&[
        "*MOT:\tso⌈ can ⌉ go .",
        "*CHI:\t⌊ no ⌋ .",
        "*MOT:\t⌈hello⌉ there .",
        "*CHI:\t⌊ yes ⌋ .",
        "*MOT:\tthe butt⌈er [: better] is ⌉ here .",
        "*CHI:\t⌊ oh ⌋ .",
        "*MOT:\tthe butt⌈⌉er is here .",
        "*CHI:\t⌊ ok ⌋ .",
    ]);
    let admitted = admit(&source);
    let query = OverlapQuery::of(admitted.document());

    assert_eq!(
        segment(&query, top(&query, 0)),
        (SegmentEnd::NextPoint, vec!["can".to_owned()])
    );
    assert_eq!(
        segment(&query, top(&query, 1)),
        (SegmentEnd::NextPoint, vec!["hello".to_owned()])
    );
    assert_eq!(
        segment(&query, top(&query, 2)),
        (
            SegmentEnd::NextPoint,
            vec!["tail:er".to_owned(), "is".to_owned()]
        )
    );
    assert_eq!(
        segment(&query, top(&query, 3)),
        (SegmentEnd::NextPoint, Vec::<String>::new())
    );
}
