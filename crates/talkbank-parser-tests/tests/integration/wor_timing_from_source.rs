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

//! `%wor` timing binding, over a main tier and `%wor` tier the parser built.
//!
//! # What this replaces
//!
//! `talkbank-model`'s `alignment/wor/tests.rs` built both tiers by hand for
//! twelve tests, `alignment/wor/correspondence/tests.rs` for three more and
//! `alignment/location_tests.rs` for four sidecar tests: `Word::new_unchecked("one", "one").with_inline_bullet(
//! Bullet::new(10, 20))` beside a main tier of `Word::new_unchecked("one",
//! "one")`. Each stated the CHAT it meant twice, and nothing checked that a
//! `%wor` line reading `one \u{15}10_20\u{15}` builds the word the test
//! assembled. Here each case is the two tiers as written, and the tiers are
//! whatever the parser builds.
//!
//! # The one input no parse produces
//!
//! The originals' "empty" cases held a main tier with NO content and a `%wor`
//! tier with no words. `*CHI: .` is E253, E306 and E342: an utterance with
//! nothing in it is not CHAT. The state those tests were about is ZERO
//! ELIGIBLE SLOTS, and an event-only utterance (`&=laughs .`) reaches it from
//! a parse, which additionally pins that the membership policy excludes
//! events. So the rows here are a different input arriving at the same state,
//! and say so.
//!
//! # These are METHOD RESULTS, not diagnostics
//!
//! Each test asks the binding pipeline one question and checks its answer.
//! The `Wor*` newtypes have private fields (only the pipeline mints a slot
//! index), so expectations are compared through their `get()` accessors
//! rather than by constructing the newtype, which this crate cannot do and
//! should not be able to.

use talkbank_model::alignment::{
    CorroboratedWorTimings, WorSlotMembershipPolicy, WorSlotTiming, WorTimingBinding,
    WorTimingCorrespondence, WorTimingMisfit, WorTimingSequence, WorTimingSequenceIssue,
    WorTimingSidecar, assess_wor_timing_sequence, bind_wor_timing, corroborate_wor_timing,
};
use talkbank_model::model::{Utterance, UtteranceContent};
use talkbank_parser_tests::from_source::{Media, SingleSpeaker};
use talkbank_parser_tests::test_error::TestError;

/// Guards: Replacing the owned main-tier body preserves the tier metadata,
///   parser recovery record, and canonical projection of clone-and-replace.
/// Kind: transcript
/// Not a type: An owned replacement cannot borrow the old body, but a
///   constructor could drop a parsed precode, ending, or recovery record.
///   This authored source supplies the metadata and a different body. A
///   typed recovery finding makes a missing copy of the private record visible.
/// State: Compiled authored CHAT and deliberately recorded fixture recovery.
/// Concurrency: none. Both parsers and their model observations are local.
#[test]
fn clone_with_content_preserves_main_tier_and_wor_projection() -> Result<(), TestError> {
    use talkbank_model::{ChatParser, ParseProduct};
    use talkbank_parser_tests::test_error::{ParseProductTestExt, simulated_recovery};

    const CONTROLS: &str =
        include_str!("../../../../corpus/reference/content/prelude-controls.cha");

    fn qualify(parser: &impl ChatParser) {
        let clean = ParseProduct::parse(parser, CONTROLS).expect_valid();
        let mut turns = clean.document().utterances();
        let replacement = turns
            .next()
            .expect("opening line")
            .main
            .content
            .content
            .clone();
        let mut turn = turns.next().expect("line with tier metadata").clone();
        turn.record_main_recovery(simulated_recovery());
        let source = &turn.main;
        let recovery = source.recovery().expect("fixture recovery");
        let mut legacy = source.clone();
        legacy.content.content = replacement.clone();
        let candidate = source.clone_with_content(replacement);
        assert_eq!(candidate, legacy);
        assert_eq!(candidate.recovery(), Some(recovery));
        assert_eq!(candidate.generate_wor_tier(), legacy.generate_wor_tier());
    }

    qualify(&talkbank_parser::TreeSitterParser::new()?);
    qualify(&talkbank_parser_re2c::Re2cParser::new());
    Ok(())
}

/// Guards: Without a timing tier, canonical slots carry the source leaves for
///   both identical retraced words, the replacement original and the compound,
///   with no slot for the intervening unintelligible word.
/// Kind: transcript
/// Not a type: The projection binds each selected word to its original root
///   and gives it a distinct index type. Only parsing these bytes shows that
///   both backends lower two same-spelling leaves at separate source offsets,
///   preserve the original at a replacement site and keep a compound whole.
/// State: Compiled authored CHAT. Each parser supplies its validated model.
/// Concurrency: none. All sources and model observations are local to the test.
#[test]
fn untimed_wor_source_slots_join_to_exact_word_leaves() -> Result<(), TestError> {
    use talkbank_model::alignment::helpers::{WordItem, walk_words};
    use talkbank_model::model::TranscriptName;
    use talkbank_model::{DocumentParser, NullErrorSink, RuleSelection, SourceParseAttempt};

    const SOURCE: &str = include_str!(
        "../../../../spec/notation/word-timing/main-source-slots-without-word-timing.cha"
    );

    fn qualify(parser: &impl DocumentParser) {
        let file = SourceParseAttempt::parse(parser, SOURCE)
            .admit()
            .expect("authored file parses")
            .align()
            .validated(
                RuleSelection::new(),
                &NullErrorSink,
                TranscriptName::Anonymous,
            )
            .expect("authored file validates");
        let main = &file
            .document()
            .utterances()
            .next()
            .expect("authored turn")
            .main;
        let mut all_words = Vec::new();
        walk_words(&main.content.content, None, &mut |item| match item {
            WordItem::Word(word) => all_words.push(word),
            WordItem::ReplacedWord(replaced) => all_words.push(&replaced.word),
            WordItem::Separator(_) => {}
        });

        let projection = main.wor_projection();
        let slots = projection.source_slots().collect::<Vec<_>>();
        // (All-word position, authored leaf bytes, enclosing item position).
        let expected = [
            (0, "I", 0),
            (1, "I", 0),
            (3, "wanna", 2),
            (4, "ice+cream", 3),
        ];
        assert_eq!(slots.len(), expected.len());
        for (ordinal, (slot, (word_index, text, root_index))) in
            slots.into_iter().zip(expected).enumerate()
        {
            assert_eq!(slot.index().get(), ordinal);
            let leaf = slot.main_word();
            assert!(std::ptr::eq(leaf, all_words[word_index]), "slot {ordinal}");
            let span = leaf.location.span().expect("parsed word location");
            assert_eq!(SOURCE.get(span.start()..span.end()), Some(text));
            assert!(std::ptr::eq(
                slot.source_content().content(),
                &main.content.content[root_index]
            ));
        }
        let first = all_words[0].location.span().expect("first retrace word");
        let second = all_words[1].location.span().expect("second retrace word");
        assert!(first.end() <= second.start(), "separate authored I tokens");
    }

    qualify(&talkbank_parser::TreeSitterParser::new()?);
    qualify(&talkbank_parser_re2c::Re2cParser::new());
    Ok(())
}

/// A `%wor` word bullet, as the transcript writes it.
fn bullet(start: u64, end: u64) -> String {
    format!("\u{15}{start}_{end}\u{15}")
}

/// Parse a whole file around one utterance, with or without a `%wor` tier,
/// and return the utterance that owns both tiers.
///
/// Every fixture here is VALID CHAT and the helper refuses any other verdict.
/// `@Media` is declared exactly when the `%wor` tier carries a bullet: a
/// `%wor` bullet with no `@Media` is E752, and `@Media` with no timing
/// evidence is E544. No main-tier bullet appears in this file, so the `%wor`
/// tier is the only surface that decides it.
fn utterance(main: &str, wor: Option<&str>) -> Result<Utterance, TestError> {
    let media = match wor {
        Some(wor) if wor.contains('\u{15}') => Media::Declared,
        Some(_) | None => Media::Undeclared,
    };
    let lines = match wor {
        Some(wor) => format!("*CHI:\t{main}\n%wor:\t{wor}"),
        None => format!("*CHI:\t{main}"),
    };
    SingleSpeaker {
        media,
        ..SingleSpeaker::english(&lines)
    }
    .utterance(&[])
}

/// Bind and corroborate a parsed pair, refusing anything short of
/// `Corroborated` as a fixture fault rather than a finding.
fn corroborated(utterance: &Utterance) -> Result<CorroboratedWorTimings<'_>, TestError> {
    let WorTimingBinding::CountMatched(count_matched) =
        bind_wor_timing(&utterance.main, utterance.wor_tier())
    else {
        return Err(TestError::Failure(
            "test fixture must have equal current-policy slot counts".into(),
        ));
    };
    match corroborate_wor_timing(count_matched) {
        WorTimingCorrespondence::Corroborated(corroborated) => Ok(corroborated),
        WorTimingCorrespondence::Uncorroborated(_) => Err(TestError::Failure(
            "test fixture must use the canonical `%wor` display sequence".into(),
        )),
    }
}

/// An adjacency relation projected onto plain values, since the slot and
/// duration newtypes cannot be constructed here.
#[derive(Debug, PartialEq, Eq)]
enum Issue {
    Unaligned(usize),
    NonPositiveInterval(usize, u64, u64),
}

fn issues(issues: &[WorTimingSequenceIssue]) -> Vec<Issue> {
    issues
        .iter()
        .map(|issue| match *issue {
            WorTimingSequenceIssue::Unaligned { slot } => Issue::Unaligned(slot.get()),
            WorTimingSequenceIssue::NonPositiveInterval { slot, start, end } => {
                Issue::NonPositiveInterval(slot.get(), start.get(), end.get())
            }
        })
        .collect()
}

// ── resolve_wor_timing_sidecar ──────────────────────────────────────────

/// Guards: Parsed authored timing tiers report and bind the same word population whether the
///   tier writes an xxx slot or omits it, and a written xxx binds as a stretch with its own
///   interval. Each written marker keeps its main-tier ordinal across omitted markers in
///   other lexical gaps. The cases cover complete runs, untimed markers, ambiguous placement
///   and lexical drift. An unmatched marker is refused even at the end of the sidecar,
///   after the last matched word, where no later word can expose the extra marker.
///   yyy and www have the same slot as xxx, each binding only a written marker of its own kind.
///   An xxx carrying a language marker, a form marker or a part-of-speech tag, on both tiers or
///   on the timing tier alone, is the same stretch and not a third word; that regressed once,
///   when the two tiers classified such a word differently. Each tier writes back as CHAT and
///   through JSON exactly as authored, marker and tag included.
/// Kind: contract
/// Not a type: A stretch is a different type from a word slot at every phase, and one proof
///   classifies a word for both tiers, so no assertion here separates them or compares the two
///   sides. Only parsing the authored source can establish that both backends build the stretch
///   item, which repeated marker a written bullet belongs to, whether placement rejects a
///   still-unmatched marker after consuming the main tier, whether a shifted word count is
///   reported as the count rather than as the marker it shifted, whether an unplaced sidecar
///   survives validation, whether bound offsets equal the recorded ones and
///   whether the written bytes survive both writers.
/// State: none. Compiled authored CHAT bytes.
/// Concurrency: none. Each backend admits its own borrowed fixture.
#[test]
fn authored_timing_counts_supply_both_metadata_views() -> Result<(), TestError> {
    use talkbank_model::alignment::{WorMainStretchDisposition, WorUntranscribedPlacement};
    use talkbank_model::model::TranscriptName;
    use talkbank_model::{ChatParser, RuleSelection, SourceParseAttempt, WriteChat};

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Stretch {
        Omitted,
        Written(Option<(u64, u64)>),
    }
    use Stretch::{Omitted, Written};

    fn endpoints(
        interval: Option<talkbank_model::alignment::WorRecordedInterval>,
    ) -> Option<(u64, u64)> {
        interval.map(|interval| (interval.start().get(), interval.end().get()))
    }

    enum Expected {
        Placed {
            display: &'static [&'static str],
            stretches: &'static [Stretch],
        },
        /// The word counts differ.
        WordCount { main: usize, wor: usize },
        /// The word counts agree; a written marker has no place.
        Unplaced {
            count: usize,
            reason: WorUntranscribedPlacement,
        },
    }

    struct Case {
        source: &'static str,
        name: &'static str,
        expected: Expected,
    }

    fn observe(parser: &impl ChatParser, case: &Case) -> Result<(), TestError> {
        let fail = |stage: &str| TestError::Failure(format!("{}: {stage}", case.name));
        let name = TranscriptName::for_path(std::path::Path::new(case.name));
        let validation = SourceParseAttempt::parse(parser, case.source)
            .admit()
            .map_err(|_| fail("authored fixture did not parse"))?
            .align()
            .validated(RuleSelection::new(), &talkbank_model::NullErrorSink, name);
        let valid = validation.map_err(|_| fail("authored fixture did not validate"))?;
        let document = valid.document();
        let utterance = document
            .utterances()
            .next()
            .ok_or_else(|| fail("missing turn"))?;
        let metadata = utterance
            .alignments()
            .ok_or_else(|| fail("missing computed alignments"))?;
        let wor = utterance
            .wor_tier()
            .ok_or_else(|| fail("missing supplied word tier"))?;
        let written = case
            .source
            .lines()
            .find(|line| line.starts_with("%wor:"))
            .ok_or_else(|| fail("missing authored word tier line"))?;
        assert_eq!(wor.to_chat_string(), written, "{}", case.name);
        let exported = serde_json::to_value(wor).map_err(|_| fail("word tier JSON export"))?;
        let imported: talkbank_model::WorTier =
            serde_json::from_value(exported).map_err(|_| fail("word tier JSON import"))?;
        assert_eq!(imported.to_chat_string(), written, "{}", case.name);
        let projection = utterance.main.wor_projection();
        let (sidecar, main_count, wor_count) = match case.expected {
            Expected::Placed { display, stretches } => {
                assert_eq!(
                    projection.generate_tier().untranscribed_stretches().count(),
                    0,
                    "{}: a parsed main-tier marker carries no time, so none is generated",
                    case.name
                );
                let binding = projection
                    .bind_present_timing(wor)
                    .map_err(|err| TestError::Failure(format!("{}: {err:?}", case.name)))?;
                let WorTimingCorrespondence::Corroborated(corroborated) =
                    corroborate_wor_timing(binding)
                else {
                    return Err(fail("authored slot spelling failed corroboration"));
                };
                let actual = corroborated
                    .slots()
                    .iter()
                    .map(|slot| slot.main_text())
                    .collect::<Vec<_>>();
                assert_eq!(actual, display, "{}", case.name);
                let written = corroborated
                    .untranscribed_stretches()
                    .iter()
                    .map(|stretch| (stretch.index().get(), endpoints(stretch.interval())))
                    .collect::<Vec<_>>();
                let expected_written = stretches
                    .iter()
                    .enumerate()
                    .filter_map(|(index, placement)| match *placement {
                        Omitted => None,
                        Written(interval) => Some((index, interval)),
                    })
                    .collect::<Vec<_>>();
                assert_eq!(written, expected_written, "{}", case.name);
                if !stretches.is_empty() && display.is_empty() {
                    // A tier of stretches alone has no word timing.
                    assert!(matches!(
                        assess_wor_timing_sequence(corroborated),
                        WorTimingSequence::Empty(_)
                    ));
                } else if !stretches.is_empty() {
                    let WorTimingSequence::Complete(complete) =
                        assess_wor_timing_sequence(corroborated)
                    else {
                        return Err(fail("a stretch rejected complete word timing"));
                    };
                    let dispositions = complete
                        .main_stretch_dispositions()
                        .map(|placement| match placement {
                            WorMainStretchDisposition::Omitted(index) => (index.get(), Omitted),
                            WorMainStretchDisposition::Written(stretch) => (
                                stretch.index().get(),
                                Written(endpoints(stretch.interval())),
                            ),
                        })
                        .collect::<Vec<_>>();
                    assert_eq!(
                        dispositions,
                        stretches.iter().copied().enumerate().collect::<Vec<_>>(),
                        "{}",
                        case.name
                    );
                    assert_eq!(
                        (complete.hull().start().get(), complete.hull().end().get()),
                        (0, 300),
                        "{}: the hull is of words",
                        case.name
                    );
                }
                let count = display.len();
                (WorTimingSidecar::Positional { count }, count, count)
            }
            Expected::WordCount { main, wor: words } => {
                let Err(refusal) = projection.bind_present_timing(wor) else {
                    return Err(fail("a drifted sidecar granted timing slots"));
                };
                assert!(
                    matches!(refusal.misfit(), WorTimingMisfit::WordCount(count) if count.get() == words),
                    "{}",
                    case.name
                );
                let sidecar = WorTimingSidecar::Drifted {
                    main_count: main,
                    wor_count: words,
                };
                (sidecar, main, words)
            }
            Expected::Unplaced { count, reason } => {
                let Err(refusal) = projection.bind_present_timing(wor) else {
                    return Err(fail("an unplaced sidecar granted timing slots"));
                };
                assert_eq!(
                    refusal.misfit(),
                    WorTimingMisfit::Untranscribed(reason),
                    "{}",
                    case.name
                );
                (
                    WorTimingSidecar::UnplacedUntranscribed { count, reason },
                    count,
                    count,
                )
            }
        };
        assert_eq!(
            metadata.wor_timings.as_ref(),
            Some(&sidecar),
            "{}",
            case.name
        );
        assert_eq!(
            (metadata.units.main_wor.len(), metadata.units.wor.len()),
            (main_count, wor_count),
            "{}",
            case.name,
        );
        Ok(())
    }

    macro_rules! case {
        ($source:literal, words $main:literal => $wor:literal) => {
            Case {
                source: include_str!(concat!("../../../../spec/notation/word-timing/", $source)),
                name: $source,
                expected: Expected::WordCount {
                    main: $main,
                    wor: $wor,
                },
            }
        };
        ($source:literal, unplaced $count:literal, $reason:ident) => {
            Case {
                source: include_str!(concat!("../../../../spec/notation/word-timing/", $source)),
                name: $source,
                expected: Expected::Unplaced {
                    count: $count,
                    reason: WorUntranscribedPlacement::$reason,
                },
            }
        };
        ($source:literal, $display:expr, $stretches:expr) => {
            Case {
                source: include_str!(concat!("../../../../spec/notation/word-timing/", $source)),
                name: $source,
                expected: Expected::Placed {
                    display: $display,
                    stretches: $stretches,
                },
            }
        };
    }

    let tree = talkbank_parser::TreeSitterParser::new()?;
    let native = talkbank_parser_re2c::Re2cParser::new();
    for case in [
        case!(
            "word-timing-through-retrace-and-replacement.cha",
            &["I", "um", "want", "I", "wanna", "go"],
            &[]
        ),
        case!("word-timing-sidecar-with-fewer-words.cha", words 3 => 2),
        case!("word-timing-sidecar-with-extra-words.cha", words 1 => 2),
        // The timed fragment shifts the `xxx` onto a word; the count is the
        // failure, not the marker.
        case!("wor-times-a-fragment-before-a-marker.cha", words 2 => 3),
        case!("event-without-a-timed-word.cha", &[], &[]),
        case!(
            "supplied-unintelligible-interval.cha",
            &["one", "two"],
            &[Written(Some((100, 200)))]
        ),
        case!(
            "omitted-unintelligible-slot.cha",
            &["one", "two"],
            &[Omitted]
        ),
        case!(
            "repeated-stretches-in-separate-gaps.cha",
            &["one", "two", "three"],
            &[Omitted, Written(Some((150, 200)))]
        ),
        case!(
            "unintelligible-only-utterance.cha",
            &[],
            &[Written(Some((0, 100)))]
        ),
        case!(
            "untimed-unintelligible-slot.cha",
            &["one", "two"],
            &[Written(None)]
        ),
        case!(
            "language-marked-unintelligible-slot.cha",
            &["hello", "world"],
            &[Written(Some((100, 200)))]
        ),
        case!(
            "form-marked-unintelligible-slot.cha",
            &["hello", "world"],
            &[Written(Some((100, 200)))]
        ),
        case!(
            "tagged-unintelligible-slot.cha",
            &["hello", "world"],
            &[Written(Some((100, 200)))]
        ),
        case!(
            "unintelligible-slot-marked-only-on-the-sidecar.cha",
            &["hello", "world"],
            &[Written(Some((100, 200)))]
        ),
        case!(
            "timed-phonetic-slot.cha",
            &["one", "two"],
            &[Written(Some((100, 200)))]
        ),
        case!(
            "timed-untranscribed-slot.cha",
            &["one", "two"],
            &[Written(Some((100, 200)))]
        ),
        case!(
            "untimed-phonetic-slot.cha",
            &["one", "two"],
            &[Written(None)]
        ),
        case!(
            "untimed-untranscribed-slot.cha",
            &["one", "two"],
            &[Written(None)]
        ),
        case!("omitted-phonetic-slot.cha", &["one", "two"], &[Omitted]),
        case!(
            "omitted-untranscribed-slot.cha",
            &["one", "two"],
            &[Omitted]
        ),
        case!(
            "language-marked-phonetic-slot.cha",
            &["one", "two"],
            &[Written(Some((100, 200)))]
        ),
        case!(
            "form-marked-untranscribed-slot.cha",
            &["one", "two"],
            &[Written(Some((100, 200)))]
        ),
        case!(
            "three-kinds-of-untranscribed-slot.cha",
            &["one", "two"],
            &[
                Written(Some((100, 150))),
                Written(Some((150, 200))),
                Written(Some((200, 250)))
            ]
        ),
        case!(
            "untranscribed-slot-of-another-kind.cha",
            unplaced 2,
            Unmatched
        ),
        case!(
            "two-supplied-unintelligible-intervals.cha",
            &["one", "two"],
            &[Written(Some((100, 200))), Written(Some((200, 250)))]
        ),
        case!(
            "ambiguous-unintelligible-slot.cha",
            unplaced 2,
            Ambiguous
        ),
        case!(
            "unmatched-unintelligible-slot.cha",
            unplaced 2,
            Unmatched
        ),
        case!(
            "unmatched-trailing-unintelligible-slot.cha",
            unplaced 2,
            Unmatched
        ),
    ] {
        observe(&tree, &case)?;
        observe(&native, &case)?;
    }
    Ok(())
}

// ── bind_wor_timing and corroborate_wor_timing ──────────────────────────

/// A `%wor` word with no bullet is an explicitly UNALIGNED slot, not a
/// missing one.
/// Guards: An untimed matched word remains explicitly unaligned.
/// Kind: policy
/// Not a type: WorTimingBinding, CorroboratedWorTimings and WorTimingSequence restrict subsequent
///   operations to the admitted phase. These tests exercise the admitting projection on parsed
///   source. The source's second word lacks a bullet and must retain slot identity one.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn corroborated_timings_represent_an_unaligned_slot_explicitly() -> Result<(), TestError> {
    let wor = format!("one {} two .", bullet(10, 20));
    let utterance = utterance("one two .", Some(&wor))?;
    let bound = corroborated(&utterance)?;
    assert!(matches!(
        bound.slots()[1].timing(),
        WorSlotTiming::Unaligned
    ));
    Ok(())
}

/// Unequal counts drift and expose no slots, however many `%wor` words
/// carry timing.
/// Guards: Both timing entry points report the complete drift counts.
/// Kind: contract
/// Not a type: WorTimingBinding, CorroboratedWorTimings and WorTimingSequence restrict subsequent
///   operations to the admitted phase. These tests exercise the admitting projection on parsed
///   source. The two-versus-one parsed pair must refuse count admission through each public entry
///   point.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn drifted_timings_cannot_expose_partially_zipped_slots() -> Result<(), TestError> {
    let wor = format!("ignored {} .", bullet(10, 20));
    // Valid CHAT can still refuse positional timing.
    let utterance = SingleSpeaker {
        media: Media::Declared,
        ..SingleSpeaker::english(&format!("*CHI:\tone two .\n%wor:\t{wor}"))
    }
    .utterance(&[])?;
    let WorTimingBinding::Drifted(drift) = bind_wor_timing(&utterance.main, utterance.wor_tier())
    else {
        return Err(TestError::Failure(
            "unequal current-policy slot counts must drift".into(),
        ));
    };
    assert_eq!(drift.main_count().get(), 2);
    assert!(matches!(drift.misfit(), WorTimingMisfit::WordCount(wor) if wor.get() == 1));
    let present = utterance.wor_tier().expect("authored WOR tier");
    assert_eq!(
        utterance.main.wor_projection().bind_present_timing(present),
        Err(drift)
    );
    Ok(())
}

/// An absent `%wor` tier is `Missing`; a present tier with zero slots binds
/// as count-matched at zero. The two are different states.
/// Guards: Missing and present-empty WOR produce distinct binding payloads.
/// Kind: policy
/// Not a type: WorTimingBinding, CorroboratedWorTimings and WorTimingSequence restrict subsequent
///   operations to the admitted phase. These tests exercise the admitting projection on parsed
///   source. The absent tier records one main slot, while the event-only present tier admits zero
///   slots.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn missing_wor_is_not_conflated_with_an_empty_count_matched_tier() -> Result<(), TestError> {
    let without = utterance("one .", None)?;
    let WorTimingBinding::Missing(missing) = bind_wor_timing(&without.main, without.wor_tier())
    else {
        return Err(TestError::Failure(
            "an absent tier must remain explicitly missing".into(),
        ));
    };
    assert_eq!(
        missing.membership_policy(),
        WorSlotMembershipPolicy::FilteredLexicalV1
    );
    assert_eq!(missing.main_count().get(), 1);

    let empty = utterance("&=laughs .", Some("."))?;
    let WorTimingBinding::CountMatched(bound) = bind_wor_timing(&empty.main, empty.wor_tier())
    else {
        return Err(TestError::Failure(
            "a present empty tier with zero eligible slots must bind".into(),
        ));
    };
    assert_eq!(bound.slot_count().get(), 0);
    let present = empty.wor_tier().expect("authored empty WOR tier");
    assert_eq!(
        empty.main.wor_projection().bind_present_timing(present),
        Ok(bound)
    );
    Ok(())
}

// ── assess_wor_timing_sequence ──────────────────────────────────────────

/// Zero slots is `Empty`, a state with no hull, distinct from `Complete`.
/// Guards: Zero eligible slots produce the empty sequence state.
/// Kind: policy
/// Not a type: WorTimingBinding, CorroboratedWorTimings and WorTimingSequence restrict subsequent
///   operations to the admitted phase. These tests exercise the admitting projection on parsed
///   source. An event plus punctuation-only WOR has no interval from which to construct a timing
///   hull.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn empty_count_matched_sequence_is_distinct_from_complete_timing() -> Result<(), TestError> {
    let utterance = utterance("&=laughs .", Some("."))?;
    let bound = corroborated(&utterance)?;
    let WorTimingSequence::Empty(empty) = assess_wor_timing_sequence(bound) else {
        return Err(TestError::Failure(
            "an empty binding has no timing hull".into(),
        ));
    };
    assert_eq!(empty.slot_count().get(), 0);
    Ok(())
}

/// A missing bullet and a zero-duration bullet each reject the sequence,
/// naming the slot. `30_30` also fails CHAT validation with E362; the consumer
/// independently refuses the parsed invalid interval at its own boundary.
/// Guards: Missing and zero-duration timings retain distinct rejected slot issues.
/// Kind: policy
/// Not a type: WorTimingBinding, CorroboratedWorTimings and WorTimingSequence restrict subsequent
///   operations to the admitted phase. These tests exercise the admitting projection on parsed
///   source. The authored missing middle bullet and 30..30 last bullet must report indices one and
///   two.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn incomplete_and_nonpositive_timings_are_rejected_with_slot_identity() -> Result<(), TestError> {
    let wor = format!("one {} two three {} .", bullet(10, 20), bullet(30, 30));
    let lines = format!("*CHI:\tone two three .\n%wor:\t{wor}");
    let utterance = SingleSpeaker {
        media: Media::Declared,
        ..SingleSpeaker::english(&lines)
    }
    .utterance(&["E362"])?;
    let bound = corroborated(&utterance)?;
    let WorTimingSequence::Rejected(rejected) = assess_wor_timing_sequence(bound) else {
        return Err(TestError::Failure(
            "missing and zero-duration word timing must reject the sequence".into(),
        ));
    };
    assert_eq!(rejected.slot_count().get(), 3);
    assert_eq!(
        issues(rejected.issues()),
        [Issue::Unaligned(1), Issue::NonPositiveInterval(2, 30, 30)]
    );
    Ok(())
}

// ── corroborate_wor_timing, the lexical check after a count match ───────
//
// From `alignment/wor/correspondence/tests.rs`, over parsed tiers now.

/// A same-count edit to the main tier cannot reuse the old `%wor` timing:
/// count matched, corroboration refused, the mismatch named by slot.
/// Guards: Equal counts with lexical drift retain the exact unmatched slot texts.
/// Kind: policy
/// Not a type: WorTimingBinding, CorroboratedWorTimings and WorTimingSequence restrict subsequent
///   operations to the admitted phase. The timed sidecar still needs to
///   corroborate the edited main-tier source. Both changes must be retained
///   even when an unchanged word follows the first refusal.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn a_same_count_edit_cannot_expose_timings_without_corroboration() -> Result<(), TestError> {
    let wor = format!(
        "one {} two {} three {} four {} .",
        bullet(10, 20),
        bullet(21, 30),
        bullet(31, 40),
        bullet(41, 50),
    );
    let utterance = utterance("one changed three replaced .", Some(&wor))?;
    let WorTimingBinding::CountMatched(count_matched) =
        bind_wor_timing(&utterance.main, utterance.wor_tier())
    else {
        return Err(TestError::Failure(
            "equal slot counts must reach the count-matched state".into(),
        ));
    };
    let WorTimingCorrespondence::Uncorroborated(uncorroborated) =
        corroborate_wor_timing(count_matched)
    else {
        return Err(TestError::Failure(
            "same-count lexical drift must fail closed".into(),
        ));
    };
    let mismatches: Vec<_> = uncorroborated
        .mismatches()
        .iter()
        .map(|mismatch| {
            (
                mismatch.slot().get(),
                mismatch.main_text(),
                mismatch.wor_text(),
            )
        })
        .collect();
    assert_eq!(mismatches, [(1, "changed", "two"), (3, "replaced", "four")]);
    Ok(())
}

/// The canonical display text of a filler (`um` for `&-um`) corroborates,
/// and the slot still points at the main-tier word, not at the `%wor` copy.
/// Guards: Filler display normalization preserves the actual parsed word reference.
/// Kind: contract
/// Not a type: WorTimingBinding, CorroboratedWorTimings and WorTimingSequence restrict subsequent
///   operations to the admitted phase. These tests exercise the admitting projection on parsed
///   source. The &-um source corroborates um while the carried slot still borrows that original
///   Word allocation.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn a_fillers_display_text_corroborates_without_replacing_the_word() -> Result<(), TestError> {
    let wor = format!("um {} there {} .", bullet(10, 20), bullet(21, 30));
    let utterance = utterance("&-um there .", Some(&wor))?;
    let bound = corroborated(&utterance)?;
    assert_eq!(bound.slots()[0].main_text(), "um");
    let UtteranceContent::Word(main_word) = &utterance.main.content.content[0] else {
        return Err(TestError::Failure(
            "the parsed main tier must start with the filler word".into(),
        ));
    };
    assert!(std::ptr::eq(
        bound.slots()[0].main_word(),
        main_word.as_ref()
    ));
    Ok(())
}
