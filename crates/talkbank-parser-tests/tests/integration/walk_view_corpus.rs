//! Read-only/mutable traversal correspondence over parsed reference content.
//! Domain policy is owned by the existing authored alignment specifications;
//! this contract checks that mutable access retains the same leaves and order.

use std::ops::ControlFlow;
use talkbank_model::ReadChatFile as _;

use talkbank_model::alignment::helpers::{
    ContentItem, ContentItemMut, TierDomain, WordItem, WordItemMut, try_walk_words, walk_content,
    walk_content_mut, walk_words, walk_words_mut,
};
use talkbank_model::model::{UtteranceContent, WriteChat};

// Test concurrency talkbank-parser-tests-walk-view-corpus-isolation-2: each test owns mutable
// parser models and callbacks. Authored files are read-only. No mutable model or collector is
// shared.

// Test state talkbank-parser-tests-walk-view-corpus-state-2: immutable authored specification or
// reference text is parsed independently by both actual native backends. Each test owns parser
// state and its consuming edit. The source and original path supply span checks. Pure callbacks
// and in-memory rendering expose the resulting observations. There are no child processes network
// clocks or environment mutation.

/// Guards: Standalone underline bytes retain exact nested markers and validation findings across
///   both parsers and mutable traversal
/// Kind: contract
/// Not a type: Shared descent owns domain exclusion container recursion and leaf order. ControlFlow
///   carries callback completion through every recursive edge. Mutable inspection consumes parse
///   admission and completes fresh admission before any validated observation.  The three E356/E357
///   authored sources differ by one missing marker. Native lowering rendering and unmatched-marker
///   policy must preserve those concrete differences. Early exit must return the same first native
///   leaf and invoke no later callbacks.
/// State: [talkbank-parser-tests-walk-view-corpus-state-2]
/// Concurrency: [talkbank-parser-tests-walk-view-corpus-isolation-2]
#[test]
fn nested_standalone_underline_specs_preserve_mutable_walks_and_findings() {
    use talkbank_model::model::{Line, TranscriptName};
    use talkbank_model::{ChatParser, ErrorCode};

    #[derive(Debug, PartialEq)]
    enum Leaf {
        Word(String),
        UnderlineBegin,
        UnderlineEnd,
    }
    #[derive(Clone, Copy)]
    enum Markers {
        Balanced,
        MissingEnd,
        MissingBegin,
    }
    impl Markers {
        fn leaves(self) -> Vec<Leaf> {
            use Leaf::{UnderlineBegin as B, UnderlineEnd as E, Word as W};
            match self {
                Self::Balanced => vec![
                    W("hello".into()),
                    B,
                    W("world".into()),
                    E,
                    W("again".into()),
                ],
                Self::MissingEnd => {
                    vec![W("hello".into()), B, W("world".into()), W("again".into())]
                }
                Self::MissingBegin => {
                    vec![W("hello".into()), W("world".into()), E, W("again".into())]
                }
            }
        }
        fn findings(self) -> Vec<ErrorCode> {
            match self {
                Self::Balanced => vec![],
                Self::MissingEnd => vec![ErrorCode::UnmatchedUnderlineBegin],
                Self::MissingBegin => vec![ErrorCode::UnmatchedUnderlineEnd],
            }
        }
    }
    fn check(parser: &impl ChatParser, source: &str, path: &std::path::Path, markers: Markers) {
        let parsed = talkbank_model::ErrorFreeChatFile::admit(talkbank_model::ParseProduct::parse(
            parser, source,
        ))
        .expect("authored source has no parser errors or hidden recovery");
        assert!(
            parsed.warnings().is_empty(),
            "authored source has no parser warnings"
        );
        let mut file = parsed.into_editable();
        let mut turns = 0;
        for line in file.lines_mut() {
            let Line::Utterance(utterance) = line else {
                continue;
            };
            turns += 1;
            let content = utterance.edit_tiers().main.content.content.as_mut_slice();
            assert_walk_views(content, source, path);
            for domain in [
                None,
                Some(TierDomain::Mor),
                Some(TierDomain::Pho),
                Some(TierDomain::Sin),
                Some(TierDomain::Wor),
            ] {
                let mut observed = Vec::new();
                walk_content(content, domain, &mut |item| {
                    observed.push(match item {
                        ContentItem::Word(word) => Leaf::Word(word.raw_text()),
                        ContentItem::UnderlineBegin(_) => Leaf::UnderlineBegin,
                        ContentItem::UnderlineEnd(_) => Leaf::UnderlineEnd,
                        ContentItem::ReplacedWord(_)
                        | ContentItem::Separator(_)
                        | ContentItem::Event(_)
                        | ContentItem::Pause(_)
                        | ContentItem::Action(_)
                        | ContentItem::OverlapPoint(_)
                        | ContentItem::OtherSpokenEvent(_)
                        | ContentItem::Freecode(_)
                        | ContentItem::OrphanAnnotation(_)
                        | ContentItem::Unreadable(_)
                        | ContentItem::InternalBullet(_)
                        | ContentItem::LongFeatureBegin(_)
                        | ContentItem::LongFeatureEnd(_)
                        | ContentItem::NonvocalBegin(_)
                        | ContentItem::NonvocalEnd(_)
                        | ContentItem::NonvocalSimple(_) => {
                            panic!("only words and standalone underline markers are authored")
                        }
                    })
                });
                assert_eq!(observed, markers.leaves(), "{domain:?}");
            }
        }
        assert_eq!(turns, 1);
        let reviewed = file
            .admit()
            .expect("walks preserve syntax admission")
            .into_document()
            .review_with_policy(
                talkbank_model::RuleSelection::new(),
                TranscriptName::Anonymous,
            )
            .expect("authored model review completes");
        assert_eq!(
            reviewed
                .diagnostics()
                .iter()
                .map(|error| error.code)
                .collect::<Vec<_>>(),
            markers.findings()
        );
        assert_eq!(
            reviewed
                .document()
                .unvalidated_text()
                .into_unvalidated_string(),
            source,
            "all authored markers remain observable"
        );
    }
    let tree = talkbank_parser::TreeSitterParser::new().unwrap();
    let native = talkbank_parser_re2c::Re2cParser::new();
    for (name, markers) in [
        (
            "rules/E356/balanced-standalone-markers-inside-an-annotated-group.cha",
            Markers::Balanced,
        ),
        (
            "rules/E356/delete-the-standalone-closing-marker-inside-the-group.cha",
            Markers::MissingEnd,
        ),
        (
            "rules/E357/delete-the-standalone-opening-marker-inside-the-group.cha",
            Markers::MissingBegin,
        ),
    ] {
        let path = talkbank_parser_tests::repo_paths::spec_path(name);
        let source = talkbank_parser_tests::repo_paths::spec_example(name);
        check(&tree, &source, &path, markers);
        check(&native, &source, &path, markers);
    }
}

/// Guards: Authored nested exclusions and code switches retain exact per-domain leaves and
///   innermost languages after mutable inspection
/// Kind: contract
/// Not a type: Shared descent owns domain exclusion container recursion and leaf order. ControlFlow
///   carries callback completion through every recursive edge. Mutable inspection consumes parse
///   admission and completes fresh admission before any validated observation.  The reference bytes
///   select distinct exclusion and language semantics. Both native backends must lower those bytes
///   and fresh post-inspection validation must retain their exact annotations. First-leaf early
///   exit is independently observed.
/// State: [talkbank-parser-tests-walk-view-corpus-state-2]
/// Concurrency: [talkbank-parser-tests-walk-view-corpus-isolation-2]
#[test]
fn nested_word_annotations_preserve_domain_exclusion_and_language_scope() {
    use talkbank_model::ChatParser;
    use talkbank_model::alignment::helpers::walk_words_scoped;
    use talkbank_model::model::{CodeSwitchSpan, Line, TranscriptName};

    #[derive(Clone, Copy, Debug)]
    enum Control {
        Exclusion,
        LanguageScope,
        GroupExclusion,
    }

    fn check(parser: &impl ChatParser, source: &str, path: &std::path::Path) {
        let parsed = talkbank_model::ErrorFreeChatFile::admit(talkbank_model::ParseProduct::parse(
            parser, source,
        ))
        .expect("authored source has no parser errors or hidden recovery");
        assert!(
            parsed.warnings().is_empty(),
            "authored source has no parser warnings"
        );
        let mut file = parsed.into_editable();
        let mut utterances: Vec<_> = (file.lines_mut())
            .into_iter()
            .filter_map(|line| match line {
                Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
                Line::Unreadable(line) => {
                    panic!(
                        "a test fixture holds an unreadable line: {:?}",
                        line.bytes()
                    )
                }
                Line::Utterance(utterance) => Some(utterance),
                Line::Header(_) => None,
            })
            .collect();
        let [excluded, scoped, group_excluded] = utterances.as_mut_slice() else {
            panic!("three authored annotation controls");
        };
        for (control, utterance) in [
            (Control::Exclusion, excluded),
            (Control::LanguageScope, scoped),
            (Control::GroupExclusion, group_excluded),
        ] {
            assert_walk_views(
                utterance.edit_tiers().main.content.content.as_mut_slice(),
                source,
                path,
            );
            for domain in [
                None,
                Some(TierDomain::Mor),
                Some(TierDomain::Pho),
                Some(TierDomain::Sin),
                Some(TierDomain::Wor),
                Some(TierDomain::Speech),
            ] {
                let expected = match (control, domain) {
                    (Control::Exclusion, Some(TierDomain::Mor)) => {
                        vec![("hello", None), ("after", None)]
                    }
                    (Control::GroupExclusion, Some(TierDomain::Mor)) => vec![("after", None)],
                    (
                        Control::Exclusion | Control::GroupExclusion,
                        None
                        | Some(
                            TierDomain::Pho
                            | TierDomain::Sin
                            | TierDomain::Wor
                            | TierDomain::Speech,
                        ),
                    ) => vec![("hello", None), ("there", None), ("after", None)],
                    (Control::LanguageScope, _) => vec![
                        ("hello", Some("eng")),
                        ("hola", Some("spa")),
                        ("after", None),
                    ],
                };
                let mut observed = Vec::new();
                walk_words_scoped(
                    &utterance.main.content.content,
                    domain,
                    &mut |item, scope| {
                        let WordItem::Word(word) = item else {
                            panic!("controls contain only spoken words");
                        };
                        let language = match scope.span() {
                            None => None,
                            Some(CodeSwitchSpan::Explicit(code)) => Some(code.as_str()),
                            Some(CodeSwitchSpan::Shortcut) => {
                                panic!("only explicit scopes are authored")
                            }
                        };
                        observed.push((word.raw_text(), language));
                    },
                );
                assert_eq!(
                    observed
                        .iter()
                        .map(|(word, scope)| (word.as_str(), *scope))
                        .collect::<Vec<_>>(),
                    expected,
                    "control {control:?}, domain {domain:?}"
                );
                let mut content_words = Vec::new();
                walk_content(&utterance.main.content.content, domain, &mut |item| {
                    let ContentItem::Word(word) = item else {
                        panic!("controls contain only spoken words");
                    };
                    content_words.push(word.raw_text());
                });
                assert_eq!(
                    content_words,
                    expected.iter().map(|(word, _)| *word).collect::<Vec<_>>()
                );
            }
        }
        let checked = file
            .admit()
            .expect("walks preserve syntax admission")
            .validated(
                talkbank_model::RuleSelection::new(),
                &talkbank_model::NullErrorSink,
                TranscriptName::Anonymous,
            )
            .expect("authored annotations remain valid after mutable inspection");
        assert_eq!(
            checked.to_chat_string(),
            source,
            "walking never changes annotations"
        );
    }
    let path = talkbank_parser_tests::repo_paths::workspace_root()
        .join("corpus/reference/annotation/nested-word-annotations.cha");
    let source = std::fs::read_to_string(&path).expect("authored nested annotations");
    check(
        &talkbank_parser::TreeSitterParser::new().unwrap(),
        &source,
        &path,
    );
    check(&talkbank_parser_re2c::Re2cParser::new(), &source, &path);
}

// Test concurrency talkbank-parser-tests-walk-view-corpus-isolation: the canonical immutable
// corpus and per-fixture OnceLock admission are shared safely. Each test owns only its parser
// handle and observation counters.

// Test state talkbank-parser-tests-walk-view-corpus-state: the canonical immutable ChatFixture
// owns source path bytes and its shared complete clean native parse. These read-only contracts
// borrow that exact model. Existing corpus discovery may initialize once. There are no child
// processes network clocks or environment mutation.

/// Guards: Reference action spelling distinguishes bare zero and annotated pointing in actual
///   groups
/// Kind: wire
/// Not a type: Shared descent owns domain exclusion container recursion and leaf order. ControlFlow
///   carries callback completion through every recursive edge. Mutable inspection consumes parse
///   admission and completes fresh admission before any validated observation.  Native lowering
///   must retain the two authored zero-action forms and their exact rendered suffixes.
///   Constructor-level content variants alone cannot establish the external zero spelling
///   association.
/// State: [talkbank-parser-tests-walk-view-corpus-state]
/// Concurrency: [talkbank-parser-tests-walk-view-corpus-isolation]
#[test]
fn reference_groups_keep_bare_and_annotated_actions_distinct() {
    use talkbank_model::model::{BracketedItem, ContentStructure, Descend};
    use talkbank_parser::TreeSitterParser;
    let corpus =
        talkbank_parser_tests::chat_corpus::ChatCorpus::reference().expect("reference corpus");
    let fixture = corpus
        .fixtures()
        .iter()
        .find(|fixture| {
            fixture
                .path()
                .ends_with("edge-cases/bracketed-content-combinations.cha")
        })
        .expect("authored group combinations");
    let parser = TreeSitterParser::new().expect("parser");
    let file = fixture
        .parsed_tree_sitter(&parser)
        .expect("reference parses");
    let mut bare = 0;
    let mut annotated = 0;
    for utterance in file.utterances() {
        for item in &utterance.main.content.content {
            item.structure().walk(&mut |structure| {
                if let ContentStructure::Group(group) = structure {
                    for child in &group.content().content {
                        if let BracketedItem::Action(action) = child {
                            assert_eq!(action.to_chat_string(), "0");
                            bare += 1;
                        } else if let BracketedItem::AnnotatedAction(action) = child {
                            assert_eq!(action.to_chat_string(), "0 [=! points]");
                            annotated += 1;
                        }
                    }
                }
                Descend::Into
            });
        }
    }
    assert_eq!((bare, annotated), (1, 1));
}

/// Guards: CA overlap reference preserves standalone and attached opening and closing marks
/// Kind: wire
/// Not a type: Shared descent owns domain exclusion container recursion and leaf order. ControlFlow
///   carries callback completion through every recursive edge. Mutable inspection consumes parse
///   admission and completes fresh admission before any validated observation.  Five authored CA
///   turns select independent top bottom indexed and attached-marker spellings. The native parser
///   must retain their actual positions and distinguish standalone overlap content from a
///   word-owned mark.
/// State: [talkbank-parser-tests-walk-view-corpus-state]
/// Concurrency: [talkbank-parser-tests-walk-view-corpus-isolation]
#[test]
fn reference_overlap_queries_distinguish_open_close_and_lexical_items() {
    use talkbank_parser::TreeSitterParser;
    #[derive(Clone, Copy)]
    enum Position {
        Open,
        Close,
        Lexical,
        WordClosing(&'static str),
    }
    use Position::{Close as C, Lexical as W, Open as O};
    // Authored item order, independent of the marker classification methods.
    // The first turn includes both plain and indexed top brackets; the next
    // two supply their bottom counterparts. Attached closing marks in the last
    // two turns belong to WordContent, not standalone UtteranceContent.
    let expected: &[&[Position]] = &[
        &[O, W, C, O, W, C],
        &[O, W, C],
        &[O, W, C],
        &[O, W, Position::WordClosing("⌉"), W, W],
        &[W, W, O, W, Position::WordClosing("⌋")],
    ];
    let corpus =
        talkbank_parser_tests::chat_corpus::ChatCorpus::reference().expect("reference corpus");
    let fixture = corpus
        .fixtures()
        .iter()
        .find(|fixture| fixture.path().ends_with("ca/overlaps.cha"))
        .expect("authored CA overlaps");
    let parser = TreeSitterParser::new().expect("parser");
    let file = fixture
        .parsed_tree_sitter(&parser)
        .expect("reference parses");
    assert_eq!(file.utterances().count(), expected.len());
    for (utterance, expected) in file.utterances().zip(expected) {
        let content = &utterance.main.content.content;
        assert_eq!(content.len(), expected.len());
        for (item, position) in content.iter().zip(*expected) {
            assert_eq!(item.is_opening_overlap(), matches!(position, O));
            assert_eq!(item.is_closing_overlap(), matches!(position, C));
            match position {
                O | C => assert!(matches!(item, UtteranceContent::OverlapPoint(_))),
                W => assert!(matches!(item, UtteranceContent::Word(_))),
                Position::WordClosing(expected) => {
                    let UtteranceContent::Word(word) = item else {
                        panic!("attached marker belongs to a word");
                    };
                    let Some(talkbank_model::model::WordContent::OverlapPoint(point)) =
                        word.content().last()
                    else {
                        panic!("word retains its closing marker");
                    };
                    assert_eq!(point.to_chat_string(), *expected);
                }
            }
        }
    }
}

pub(super) fn assert_walk_views(
    content: &mut [UtteranceContent],
    source: &str,
    path: &std::path::Path,
) -> usize {
    let original = content.to_vec();
    let mut separators = 0;
    walk_content(&original, None, &mut |item| {
        if let ContentItem::Separator(separator) = item {
            let spelling = separator.to_chat_string();
            assert_eq!(
                source.get(separator.location().span().expect("located").to_range()),
                Some(spelling.as_str())
            );
            assert_eq!(separator.to_string(), spelling);
            assert!(
                super::assert_output_refusals(|writer| write!(writer, "{separator}"), path,) > 0
            );
            separators += 1;
        }
    });
    for domain in [
        None,
        Some(TierDomain::Mor),
        Some(TierDomain::Pho),
        Some(TierDomain::Sin),
        Some(TierDomain::Wor),
    ] {
        let mut expected = Vec::new();
        walk_content(&original, domain, &mut |item| expected.push(item));
        let mut expected = expected.into_iter();
        walk_content_mut(content, domain, &mut |actual| {
            let expected = expected.next().expect("mutable walker must not add a leaf");
            compare_content(expected, actual);
        });
        assert!(
            expected.next().is_none(),
            "mutable walker must not omit a leaf"
        );

        let mut expected = Vec::new();
        walk_words(&original, domain, &mut |item| expected.push(item));
        let mut visits = 0;
        let first = try_walk_words(&original, domain, &mut |item| {
            visits += 1;
            ControlFlow::Break(item)
        });
        match (expected.first(), first) {
            (None, ControlFlow::Continue(())) => assert_eq!(visits, 0),
            (Some(WordItem::Word(expected)), ControlFlow::Break(WordItem::Word(actual))) => {
                assert_eq!(visits, 1);
                assert!(std::ptr::eq(*expected, actual));
            }
            (
                Some(WordItem::ReplacedWord(expected)),
                ControlFlow::Break(WordItem::ReplacedWord(actual)),
            ) => {
                assert_eq!(visits, 1);
                assert!(std::ptr::eq(*expected, actual));
            }
            (
                Some(WordItem::Separator(expected)),
                ControlFlow::Break(WordItem::Separator(actual)),
            ) => {
                assert_eq!(visits, 1);
                assert!(std::ptr::eq(*expected, actual));
            }
            _ => panic!("early exit must return the original first leaf and stop its descent"),
        }
        let mut expected = expected.into_iter();
        walk_words_mut(content, domain, &mut |actual| {
            let expected = expected
                .next()
                .expect("mutable word walker must not add a leaf");
            match actual {
                WordItemMut::Word(right) => {
                    let WordItem::Word(left) = expected else {
                        panic!("word kind/order changed")
                    };
                    assert_eq!(left, &*right);
                }
                WordItemMut::ReplacedWord(right) => {
                    let WordItem::ReplacedWord(left) = expected else {
                        panic!("replacement kind/order changed")
                    };
                    assert_eq!(left, &*right);
                }
                WordItemMut::Separator(right) => {
                    let WordItem::Separator(left) = expected else {
                        panic!("separator kind/order changed")
                    };
                    assert_eq!(left, &*right);
                }
            }
        });
        assert!(
            expected.next().is_none(),
            "mutable word walker must not omit a leaf"
        );
        assert_eq!(
            content,
            original.as_slice(),
            "borrowing views must preserve the complete model"
        );
    }
    separators
}

fn compare_content(expected: ContentItem<'_>, actual: ContentItemMut<'_>) {
    // Expand to an exhaustive match over the mutable view. No debug strings,
    // serialization or handwritten CHAT classification stand in for typed data.
    macro_rules! compare_variants {
        ($($variant:ident),+ $(,)?) => {
            match actual {
                $(ContentItemMut::$variant(right) => {
                    let ContentItem::$variant(left) = expected else {
                        panic!("content kind/order changed: expected {}", stringify!($variant));
                    };
                    assert_eq!(left, &*right);
                }),+
            }
        };
    }
    compare_variants!(
        Word,
        ReplacedWord,
        Separator,
        Event,
        Pause,
        Action,
        OverlapPoint,
        OtherSpokenEvent,
        Freecode,
        OrphanAnnotation,
        Unreadable,
        InternalBullet,
        LongFeatureBegin,
        LongFeatureEnd,
        UnderlineBegin,
        UnderlineEnd,
        NonvocalBegin,
        NonvocalEnd,
        NonvocalSimple
    );
}
