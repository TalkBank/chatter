//! The indexed source parse: the spans, model nodes and admitted bullet
//! intervals a consumer of an error-free transcript reads without walking the
//! model. Both backends index authored CHAT under complete admission and
//! carry one error-free parse through the transition to deferred timing.

use talkbank_model::model::{ContentNesting, MediaTiming, SelectedMedia, TranscriptName};
use talkbank_model::{DocumentParser, Location, NullErrorSink, RuleSelection};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;
use talkbank_transform::{
    AdmittedSourceChat, ErrorFreeSourceChat, IndexedLine, IndexedSourceChat, SourceIndexRefusal,
    parse_source_with_parser,
};

// Test state: [authored-constants], declared in `overlap_queries.rs`.

// Test concurrency indexed-own-parse: each test builds its own parsers and parses;
// nothing is shared between tests.

/// An authored transcript with distinct written and selected media positions.
const TIMED: &str = include_str!("../../../../corpus/reference/audio/indexed-main-media-order.cha");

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
    retraces: Vec<(String, ContentNesting)>,
    /// Each freecode's source and its node's code text.
    freecodes: Vec<(String, String)>,
    terminal: Option<ReadBullet>,
    internal: Vec<ReadBullet>,
    first_written: Option<ReadBullet>,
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
        .map(|indexed| {
            let model = indexed.utterance();
            let first_written = indexed.first_written_media_bullet();
            let selected = indexed.selected_media();
            let observation = |timed: talkbank_transform::TimedBullet<'_>| {
                (
                    Location::Located(timed.source().span()),
                    timed.timing().written(),
                )
            };
            assert_eq!(
                first_written.map(observation),
                model
                    .main
                    .content
                    .first_written_media_bullet()
                    .and_then(|first| first.state().as_parsed())
                    .map(|bullet| (bullet.location, bullet.timing)),
            );
            assert_eq!(
                selected.map(|position| position.map(observation)),
                model
                    .selected_media_bullet()
                    .map(|position| position.map(|bullet| (bullet.location, bullet.timing))),
            );
            ReadUtterance {
                line: indexed.line().get(),
                main_tier: indexed.main_tier().text().to_owned(),
                retraces: indexed
                    .retraces()
                    .map(|retrace| (retrace.source().text().to_owned(), retrace.nesting()))
                    .collect(),
                freecodes: indexed
                    .freecodes()
                    .map(|code| (code.source().text().to_owned(), code.code().to_owned()))
                    .collect(),
                terminal: indexed.terminal_bullet().map(read_bullet),
                internal: indexed.internal_bullets().map(read_bullet).collect(),
                first_written: first_written.map(read_bullet),
                selected: selected.map(|position| position.map(read_bullet)),
            }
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
///   on the same bytes. The first written and timing-selected bullets come from the expected
///   positions after complete admission.
/// Kind: contract
/// Not a type: The index promises spans the parsers measured on external bytes; that each span
///   covers the construct a consumer expects is a fact about those producers, checked here on
///   authored source for both backends. Selection depends on the actual written order and depth.
/// State: [authored-constants]
/// Concurrency: [indexed-own-parse]
#[test]
fn an_admitted_parse_indexes_its_spans_and_bullets() {
    let tree_sitter = TreeSitterParser::new().expect("parser");
    let re2c = Re2cParser::new();
    let admitted = [admit(&tree_sitter, TIMED), admit(&re2c, TIMED)];
    let [first, second] = admitted
        .each_ref()
        .map(|parse| parse.index().expect("indexed"));
    let (headers, utterances) = read(&first);
    let lines = read_lines(&first);
    let (other_headers, other_utterances) = read(&second);
    assert_eq!(headers, other_headers);
    assert_eq!(utterances, other_utterances);
    assert_eq!(lines, read_lines(&second));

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
    assert_eq!(kinds, "hhhhhhhuuhuuuuuh");
    assert!(
        matches!(&lines[9], ReadLine::Header(9, text) if text.starts_with("@Comment:\ta note"))
    );
    let utterance_lines: Vec<usize> = utterances.iter().map(|utterance| utterance.line).collect();
    assert_eq!(utterance_lines, [7, 8, 10, 11, 12, 13, 14]);

    let expected_headers = [
        "@UTF8",
        "@Begin",
        "@Languages:\teng",
        "@Participants:\tCHI Target_Child, MOT Mother",
        "@ID:\teng|sample|CHI|||||Target_Child|||",
        "@ID:\teng|sample|MOT|||||Mother|||",
        "@Media:\tindexed-main-media-order, audio",
        "@Comment:\ta note between turns",
        "@End",
    ];
    assert_eq!(headers.len(), expected_headers.len());
    for ((_, header), expected) in headers.iter().zip(expected_headers) {
        assert!(header.starts_with(expected), "{header:?} is {expected:?}");
    }
    let header_lines: Vec<usize> = headers.iter().map(|(line, _)| *line).collect();
    assert_eq!(header_lines, [0, 1, 2, 3, 4, 5, 6, 9, 15]);

    let [
        timed,
        continued,
        internal_only,
        nested,
        nested_bullet,
        nested_then_direct,
        untimed,
    ] = utterances.as_slice()
    else {
        panic!("seven utterances, got {utterances:?}");
    };

    assert!(timed.main_tier.starts_with("*MOT:\tready "));
    assert!(timed.main_tier.contains("cookie . \u{15}450_900\u{15}"));
    assert_eq!(
        timed.retraces,
        [("<I want> [/]".to_owned(), ContentNesting::TopLevel)]
    );
    assert_eq!(
        timed.freecodes,
        [("[^ note]".to_owned(), "note".to_owned())]
    );
    assert_eq!(timed.internal, [bullet("100_400", 100, 400)]);
    assert_eq!(timed.first_written, Some(bullet("100_400", 100, 400)));
    assert_eq!(timed.terminal, Some(bullet("450_900", 450, 900)));
    assert_eq!(
        timed.selected,
        Some(SelectedMedia::Terminal(bullet("450_900", 450, 900)))
    );

    assert!(continued.main_tier.starts_with("*CHI:\there"));
    assert!(continued.main_tier.contains("now . \u{15}1000_1200\u{15}"));
    assert!(continued.retraces.is_empty() && continued.freecodes.is_empty());
    assert!(continued.internal.is_empty());
    assert_eq!(continued.terminal, Some(bullet("1000_1200", 1000, 1200)));
    assert_eq!(continued.first_written, continued.terminal);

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
                ContentNesting::TopLevel
            ),
            ("<want> [/]".to_owned(), ContentNesting::Nested),
        ]
    );
    let note = ("[^ note]".to_owned(), "note".to_owned());
    assert_eq!(nested.freecodes, [note.clone(), note]);

    // A bullet nested in a retrace is one of the tier's bullets (E362 judges
    // it) but does not time the utterance.
    assert_eq!(nested_bullet.internal, [bullet("2000_2100", 2000, 2100)]);
    assert_eq!(nested_bullet.terminal, None);
    assert_eq!(nested_bullet.selected, None);
    assert_eq!(
        nested_bullet.first_written,
        Some(bullet("2000_2100", 2000, 2100))
    );

    assert_eq!(
        nested_then_direct.first_written,
        Some(bullet("2200_2300", 2200, 2300))
    );
    assert_eq!(
        nested_then_direct.selected,
        Some(SelectedMedia::Internal(bullet("2400_2500", 2400, 2500)))
    );
    assert_eq!(untimed.first_written, None);
    assert_eq!(untimed.selected, None);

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

/// A transcript that parses cleanly and breaks one timing rule that a
/// structural merge defers: its second bullet starts before the first
/// (E701 on the speaker's timeline, E362 on the document's).
const OUT_OF_ORDER: &str = include_str!("../../../../spec/rules/E701/bullet-before-previous.cha");

/// A transcript that parses cleanly and holds a backward terminal bullet,
/// which complete validation and deferral both refuse (E362).
const BACKWARD: &str =
    include_str!("../../../../spec/rules/E362/a-bullet-that-ends-before-it-starts.cha");
const BACKWARD_INTERNAL: &str =
    include_str!("../../../../spec/rules/E362/an-internal-bullet-that-ends-before-it-starts.cha");

/// Guards: A file that parses cleanly but is not valid (its bullets out of order) is indexed
///   on the error-free route and on the deferred-timing route, which carries the speaker timing
///   finding as an obligation. Advancing to deferred timing preserves the indexed spans on
///   both backends.
/// Kind: contract
/// Not a type: Whether these bytes are valid, and which findings deferral hands back, is
///   validation's verdict on external input; the types only route each verdict to its owner.
/// State: the authored E701 spec example `bullet-before-previous.cha`, parsed once per backend
///   before advancing to timing deferral.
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

/// What a consumer reads from one index: every line, then headers and utterances.
type ReadIndex = (Vec<ReadLine>, (Vec<(usize, String)>, Vec<ReadUtterance>));

fn index_invalid_but_clean(parser: &impl DocumentParser) -> ReadIndex {
    let unvalidated = error_free(parser, OUT_OF_ORDER);
    let read_one = |indexed: IndexedSourceChat<'_>| (read_lines(&indexed), read(&indexed));
    let from_error_free = read_one(unvalidated.index().expect("indexed"));
    let deferring = unvalidated
        .admit_deferring_timing(
            RuleSelection::new(),
            TranscriptName::Anonymous,
            &NullErrorSink,
        )
        .expect("the fixture is valid save for deferred timing");
    assert!(
        !deferring
            .deferred()
            .deferred_timing()
            .speaker_timing()
            .is_empty(),
        "the out-of-order bullet is deferred, not reported"
    );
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
/// State: the authored E362 terminal and internal backward-bullet examples, parsed once
///   each per backend. The index and deferral receive the same parse.
/// Concurrency: [indexed-own-parse]
#[test]
fn an_unvalidated_parse_refuses_a_backward_bullet() {
    let tree_sitter = TreeSitterParser::new().expect("parser");
    let re2c = Re2cParser::new();
    for example in [BACKWARD, BACKWARD_INTERNAL] {
        refuses_backward_bullet(&tree_sitter, example);
        refuses_backward_bullet(&re2c, example);
    }
}

fn refuses_backward_bullet(parser: &impl DocumentParser, example: &str) {
    let unvalidated = error_free(parser, example);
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
