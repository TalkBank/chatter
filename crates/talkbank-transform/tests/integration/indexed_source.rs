//! The indexed source parse: the spans, model nodes and admitted bullet
//! intervals a consumer of an error-free transcript reads without walking the
//! model. Every input is authored minimal CHAT, parsed by both backends, and
//! indexed by every route: an error-free parse, a parse admitted with its
//! timing deferred, and a valid one.

use talkbank_model::model::{MediaTiming, SelectedMedia, TranscriptName};
use talkbank_model::{DocumentParser, Location, NullErrorSink, RuleSelection};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;
use talkbank_transform::{
    AdmittedSourceChat, DeferredTimingSourceChat, ErrorFreeSourceChat, IndexedLine,
    IndexedSourceChat, RetraceNesting, SourceIndexRefusal, parse_source_with_parser,
};

// Test state: [authored-constants], declared in `overlap_queries.rs`.

// Test concurrency indexed-own-parse: each test builds its own parsers and parses;
// nothing is shared between tests.

/// A transcript of five utterances, valid to Chatter and to CLAN CHECK, with
/// a comment header between the second and third:
///
/// 1. a retrace, a freecode, an internal and a terminal bullet;
/// 2. a terminal bullet only, the tier continuing onto a second line;
/// 3. an internal bullet only, directly in the tier's content;
/// 4. a retrace nested in a retrace, and two identical freecodes, one inside
///    the outer retrace and one at top level;
/// 5. an internal bullet only, nested inside a retrace, which is indexed but
///    does not time the utterance.
const TIMED: &str = "@UTF8\n@Begin\n@Languages:\teng\n\
    @Participants:\tCHI Target_Child, MOT Mother\n\
    @ID:\teng|corpus|CHI|||||Target_Child|||\n\
    @ID:\teng|corpus|MOT|||||Mother|||\n\
    @Media:\tindexed, audio\n\
    *MOT:\tready \u{15}100_400\u{15} <I want> [/] I need [^ note] cookie . \u{15}100_900\u{15}\n\
    *CHI:\there\n\tnow . \u{15}1000_1200\u{15}\n\
    @Comment:\ta note between turns\n\
    *MOT:\tyes \u{15}1300_1500\u{15} .\n\
    *CHI:\t<I [^ note] <want> [/] want> [//] I [^ note] need it . \u{15}1600_1900\u{15}\n\
    *MOT:\t<ready \u{15}2000_2100\u{15} go> [/] go .\n\
    @End\n";

/// A bullet as a consumer reads it: its source text and admitted interval.
type ReadBullet = (String, MediaTiming);

/// What a consumer reads from one utterance of the index, as owned values,
/// so the two backends' indexes can be compared whole.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ReadUtterance {
    /// The model line the index says the utterance is on.
    line: usize,
    main_tier: String,
    /// Each retrace's source and its nesting.
    retraces: Vec<(String, RetraceNesting)>,
    /// Each freecode's source and its node's code text.
    freecodes: Vec<(String, String)>,
    terminal: Option<ReadBullet>,
    internal: Vec<ReadBullet>,
    selected: Option<SelectedMedia<ReadBullet>>,
}

/// One line of [`IndexedSourceChat::lines`] as a consumer reads it: the
/// model line it names, and a header line's text or an utterance's main tier.
#[derive(Clone, Debug, PartialEq, Eq)]
enum ReadLine {
    Header(usize, String),
    Utterance(usize, String),
}

fn admit<'s>(parser: &impl DocumentParser, source: &'s str) -> AdmittedSourceChat<'s> {
    parse_source_with_parser(parser, source)
        .admit(TranscriptName::Anonymous, &NullErrorSink)
        .expect("the fixture is a valid transcript")
}

fn error_free<'s>(parser: &impl DocumentParser, source: &'s str) -> ErrorFreeSourceChat<'s> {
    parse_source_with_parser(parser, source)
        .admit_error_free(&NullErrorSink)
        .expect("the fixture parses cleanly")
}

fn deferred<'s>(parser: &impl DocumentParser, source: &'s str) -> DeferredTimingSourceChat<'s> {
    error_free(parser, source)
        .admit_deferring_timing(
            RuleSelection::new(),
            TranscriptName::Anonymous,
            &NullErrorSink,
        )
        .expect("the fixture is valid save for deferred timing")
}

fn read_lines(indexed: &IndexedSourceChat<'_>) -> Vec<ReadLine> {
    indexed
        .lines()
        .map(|line| match line {
            IndexedLine::Header(header) => {
                ReadLine::Header(header.line().get(), header.source().text().to_owned())
            }
            IndexedLine::Utterance(utterance) => ReadLine::Utterance(
                utterance.line().get(),
                utterance.main_tier().text().to_owned(),
            ),
        })
        .collect()
}

fn read_bullet(bullet: talkbank_transform::TimedBullet<'_>) -> ReadBullet {
    (bullet.source().text().to_owned(), bullet.timing())
}

fn read(indexed: &IndexedSourceChat<'_>) -> (Vec<(usize, String)>, Vec<ReadUtterance>) {
    let headers = indexed
        .header_lines()
        .map(|header| (header.line().get(), header.source().text().to_owned()))
        .collect();
    let utterances = indexed
        .utterances()
        .map(|utterance| ReadUtterance {
            line: utterance.line().get(),
            main_tier: utterance.main_tier().text().to_owned(),
            retraces: utterance
                .retraces()
                .map(|retrace| (retrace.source().text().to_owned(), retrace.nesting()))
                .collect(),
            freecodes: utterance
                .freecodes()
                .map(|code| (code.source().text().to_owned(), code.code().to_owned()))
                .collect(),
            terminal: utterance.terminal_bullet().map(read_bullet),
            internal: utterance.internal_bullets().map(read_bullet).collect(),
            selected: utterance
                .selected_media()
                .map(|selected| selected.map(read_bullet)),
        })
        .collect();
    (headers, utterances)
}

fn interval(start_ms: u64, end_ms: u64) -> MediaTiming {
    MediaTiming::try_new(start_ms, end_ms).expect("an authored positive interval")
}

fn bullet(text: &str, start_ms: u64, end_ms: u64) -> ReadBullet {
    (format!("\u{15}{text}\u{15}"), interval(start_ms, end_ms))
}

/// Guards: A source parse indexes every line in document order, each entry naming its model
///   line (headers and utterances read alone know theirs), every header line, each main
///   tier with its continuation line, each retrace with its nesting, each freecode with its node
///   and code (two identical freecodes on one line stay two entries), and its terminal and
///   internal bullets, nested ones included, with admitted intervals; both backends locate them
///   on the same bytes, and the error-free, deferred-timing and valid routes index identically.
/// Kind: contract
/// Not a type: The index promises spans the parsers measured on external bytes; that each span
///   covers the construct a consumer expects is a fact about those producers, checked here on
///   authored source for both backends. The three routes share one builder by construction; the
///   comparison pins that the validating transitions between them leave the parse unchanged.
/// State: [authored-constants]
/// Concurrency: [indexed-own-parse]
#[test]
fn an_admitted_parse_indexes_its_spans_and_bullets() {
    let tree_sitter = TreeSitterParser::new().expect("parser");
    let re2c = Re2cParser::new();
    let admitted = [admit(&tree_sitter, TIMED), admit(&re2c, TIMED)];
    let unvalidated = [error_free(&tree_sitter, TIMED), error_free(&re2c, TIMED)];
    let deferring = [deferred(&tree_sitter, TIMED), deferred(&re2c, TIMED)];
    let [first, second] = admitted
        .each_ref()
        .map(|parse| parse.index().expect("indexed"));
    let others: Vec<IndexedSourceChat<'_>> = unvalidated
        .iter()
        .map(|parse| parse.index().expect("indexed"))
        .chain(
            deferring
                .iter()
                .map(|parse| parse.index().expect("indexed")),
        )
        .collect();
    let (headers, utterances) = read(&first);
    let lines = read_lines(&first);
    for other in std::iter::once(&second).chain(&others) {
        assert_eq!((headers.clone(), utterances.clone()), read(other));
        assert_eq!(lines, read_lines(other));
    }

    // Document order: the comment header sits between the second and third
    // utterances, and each line of the model is one line of the index, which
    // names its own model line (the n-th item is line n, and `IndexedLine::line`
    // agrees with the entry's own).
    assert_eq!(lines.len(), first.document().lines().len());
    let kinds: String = lines
        .iter()
        .enumerate()
        .map(|(position, line)| {
            let (at, kind) = match line {
                ReadLine::Header(at, _) => (*at, 'h'),
                ReadLine::Utterance(at, _) => (*at, 'u'),
            };
            assert_eq!(at, position, "{line:?}");
            kind
        })
        .collect();
    assert_eq!(kinds, "hhhhhhhuuhuuuh");
    assert!(
        first
            .lines()
            .enumerate()
            .all(|(n, line)| line.line().get() == n)
    );
    assert!(
        matches!(&lines[9], ReadLine::Header(9, text) if text.starts_with("@Comment:\ta note"))
    );
    let utterance_lines: Vec<usize> = utterances.iter().map(|utterance| utterance.line).collect();
    assert_eq!(utterance_lines, [7, 8, 10, 11, 12]);

    let expected_headers = [
        "@UTF8",
        "@Begin",
        "@Languages:\teng",
        "@Participants:\tCHI Target_Child, MOT Mother",
        "@ID:\teng|corpus|CHI|||||Target_Child|||",
        "@ID:\teng|corpus|MOT|||||Mother|||",
        "@Media:\tindexed, audio",
        "@Comment:\ta note between turns",
        "@End",
    ];
    assert_eq!(headers.len(), expected_headers.len());
    for ((_, header), expected) in headers.iter().zip(expected_headers) {
        assert!(header.starts_with(expected), "{header:?} is {expected:?}");
    }
    let header_lines: Vec<usize> = headers.iter().map(|(line, _)| *line).collect();
    assert_eq!(header_lines, [0, 1, 2, 3, 4, 5, 6, 9, 13]);

    let [timed, continued, internal_only, nested, nested_bullet] = utterances.as_slice() else {
        panic!("five utterances, got {utterances:?}");
    };

    assert!(timed.main_tier.starts_with("*MOT:\tready "));
    assert!(timed.main_tier.contains("cookie . \u{15}100_900\u{15}"));
    assert_eq!(
        timed.retraces,
        [("<I want> [/]".to_owned(), RetraceNesting::TopLevel)]
    );
    assert_eq!(
        timed.freecodes,
        [("[^ note]".to_owned(), "note".to_owned())]
    );
    assert_eq!(timed.internal, [bullet("100_400", 100, 400)]);
    assert_eq!(timed.terminal, Some(bullet("100_900", 100, 900)));
    assert_eq!(
        timed.selected,
        Some(SelectedMedia::Terminal(bullet("100_900", 100, 900)))
    );

    assert!(continued.main_tier.starts_with("*CHI:\there"));
    assert!(continued.main_tier.contains("now . \u{15}1000_1200\u{15}"));
    assert!(continued.retraces.is_empty() && continued.freecodes.is_empty());
    assert!(continued.internal.is_empty());
    assert_eq!(continued.terminal, Some(bullet("1000_1200", 1000, 1200)));

    assert_eq!(internal_only.terminal, None);
    assert_eq!(internal_only.internal, [bullet("1300_1500", 1300, 1500)]);
    assert_eq!(
        internal_only.selected,
        Some(SelectedMedia::Internal(bullet("1300_1500", 1300, 1500)))
    );

    assert_eq!(
        nested.retraces,
        [
            (
                "<I [^ note] <want> [/] want> [//]".to_owned(),
                RetraceNesting::TopLevel
            ),
            ("<want> [/]".to_owned(), RetraceNesting::Nested),
        ]
    );
    let note = ("[^ note]".to_owned(), "note".to_owned());
    assert_eq!(nested.freecodes, [note.clone(), note]);

    // A bullet nested in a retrace is one of the tier's bullets (E362 judges
    // it) but does not time the utterance.
    assert_eq!(nested_bullet.internal, [bullet("2000_2100", 2000, 2100)]);
    assert_eq!(nested_bullet.terminal, None);
    assert_eq!(nested_bullet.selected, None);

    // The two identical freecodes are told apart by span, each entry holding
    // its own node.
    let spans: Vec<_> = first
        .utterances()
        .nth(3)
        .expect("the fourth utterance")
        .freecodes()
        .map(|code| (code.source().span(), code.node().location))
        .collect();
    let [(outer, outer_node), (inner, inner_node)] = spans.as_slice() else {
        panic!("two freecodes, got {spans:?}");
    };
    assert_ne!(outer, inner);
    assert_eq!(
        (*outer_node, *inner_node),
        (Location::Located(*outer), Location::Located(*inner))
    );
}

/// Guards: The index's timing bullet is the model's selection, role and bullet, for a tier
///   with internal and terminal bullets, with a terminal bullet only, with a top-level internal
///   bullet only, and with only a nested internal bullet (which selects nothing).
/// Kind: contract
/// Not a type: The index derives the selection from the model's own position choice; this
///   pins that the admitted bullet it hands out is the one the model selected, on parses from
///   both backends, where a wrong pairing would compile.
/// State: [authored-constants]
/// Concurrency: [indexed-own-parse]
#[test]
fn the_indexed_timing_bullet_is_the_models_selection() {
    let tree_sitter = TreeSitterParser::new().expect("parser");
    let re2c = Re2cParser::new();
    for admitted in [admit(&tree_sitter, TIMED), admit(&re2c, TIMED)] {
        let indexed = admitted.index().expect("indexed");
        for utterance in indexed.utterances() {
            let from_model = utterance
                .utterance()
                .selected_media_bullet()
                .map(|chosen| chosen.map(|bullet| (bullet.location, bullet.timing)));
            let from_index = utterance.selected_media().map(|chosen| {
                chosen.map(|timed| {
                    (
                        Location::Located(timed.source().span()),
                        timed.timing().written(),
                    )
                })
            });
            assert_eq!(from_index, from_model);
        }
    }
}

/// A transcript that parses cleanly and breaks one timing rule that a
/// structural merge defers: its second bullet starts before the first
/// (E701 on the speaker's timeline, E362 on the document's).
const OUT_OF_ORDER: &str = include_str!("../../../../spec/rules/E701/bullet-before-previous.cha");

/// A transcript that parses cleanly and holds a backward terminal bullet,
/// which complete validation and deferral both refuse (E362).
const BACKWARD: &str =
    include_str!("../../../../spec/rules/E362/a-bullet-that-ends-before-it-starts.cha");

/// Guards: A file that parses cleanly but is not valid (its bullets out of order) is indexed
///   on the error-free route and on the deferred-timing route, which carries the speaker timing
///   finding as an obligation, while complete admission refuses it; both routes and both
///   backends index it identically.
/// Kind: contract
/// Not a type: Whether these bytes are valid, and which findings deferral hands back, is
///   validation's verdict on external input; the types only route each verdict to its owner.
/// State: the authored E701 spec example `bullet-before-previous.cha`, parsed and admitted
///   three ways per backend.
/// Concurrency: [indexed-own-parse]
#[test]
fn a_clean_parse_that_is_not_valid_is_indexed() {
    let tree_sitter = TreeSitterParser::new().expect("parser");
    let re2c = Re2cParser::new();
    assert_eq!(
        index_invalid_but_clean(&tree_sitter),
        index_invalid_but_clean(&re2c)
    );
}

/// What a consumer reads from [`OUT_OF_ORDER`] parsed by `parser`, after
/// checking that only the deferring and error-free routes admit it and that
/// the two index it alike.
/// What a consumer reads from one index: every line, then headers and utterances.
type ReadIndex = (Vec<ReadLine>, (Vec<(usize, String)>, Vec<ReadUtterance>));

fn index_invalid_but_clean(parser: &impl DocumentParser) -> ReadIndex {
    assert!(
        parse_source_with_parser(parser, OUT_OF_ORDER)
            .admit(TranscriptName::Anonymous, &NullErrorSink)
            .is_err(),
        "the example is not valid"
    );
    let deferring = deferred(parser, OUT_OF_ORDER);
    assert!(
        !deferring
            .deferred()
            .deferred_timing()
            .speaker_timing()
            .is_empty(),
        "the out-of-order bullet is deferred, not reported"
    );
    let unvalidated = error_free(parser, OUT_OF_ORDER);
    let read_one = |indexed: IndexedSourceChat<'_>| (read_lines(&indexed), read(&indexed));
    let from_error_free = read_one(unvalidated.index().expect("indexed"));
    assert_eq!(
        from_error_free,
        read_one(deferring.index().expect("indexed"))
    );
    from_error_free
}

/// Guards: An error-free parse holding a backward main-tier bullet is refused by the index on
///   the unvalidated route with `NonPositiveBullet`, the arm documented as reachable there,
///   while deferral, which never defers the interval rule, refuses the parse itself.
/// Kind: policy
/// Not a type: The bullet's offsets are external bytes; an interval is admitted from them at
///   this boundary, and which route may meet a backward one is the policy pinned here.
/// State: the authored E362 spec example `a-bullet-that-ends-before-it-starts.cha`, parsed
///   once per backend.
/// Concurrency: [indexed-own-parse]
#[test]
fn an_unvalidated_parse_refuses_a_backward_bullet() {
    refuses_backward_bullet(&TreeSitterParser::new().expect("parser"));
    refuses_backward_bullet(&Re2cParser::new());
}

fn refuses_backward_bullet(parser: &impl DocumentParser) {
    let unvalidated = error_free(parser, BACKWARD);
    assert!(matches!(
        unvalidated.index(),
        Err(SourceIndexRefusal::NonPositiveBullet { .. })
    ));
    assert!(
        unvalidated
            .admit_deferring_timing(
                RuleSelection::new(),
                TranscriptName::Anonymous,
                &NullErrorSink,
            )
            .is_err()
    );
}
