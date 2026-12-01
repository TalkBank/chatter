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

//! `MainTier` methods, called on a main tier the parser built.
//!
//! # What this replaces
//!
//! `talkbank-model`'s `model/content/main_tier/tests.rs` built a `MainTier`
//! by hand for twelve tests; the ten testing
//! `find_context_dependent_ca_omission`,
//! `whole_utterance_language_switch_target` and the `@s` half of `validate`
//! moved here.
//! The hand-built tier stated the input twice: `Word::new_unchecked("&~dang3",
//! "dang3").with_category(WordCategory::Nonword)` says what the text is AND
//! what the parser would make of it, and nothing checks the second against
//! the first. Here each case is the utterance as written, and the tier is
//! whatever the parser builds from it.
//!
//! # Why it moved crates, stated accurately
//!
//! A `#[cfg(test)] mod` in `src/` cannot parse (the lib-test target is a
//! second instantiation of the crate); an integration test under `tests/`
//! with a dev-dependency cycle could, as `talkbank-derive` does. This crate is
//! the cheaper home: it already depends on the tree-sitter parser.
//!
//! # These are METHOD RESULTS, not diagnostics
//!
//! So there is no single table with a code column. Each test asks one public
//! method one question and checks its answer, with the language context the
//! original supplied. Spans are compared to the parsed word's own span rather
//! than to a number the test wrote.

use talkbank_model::model::{BracketedItem, MainTier, UtteranceContent, Word};
use talkbank_parser_tests::from_source::{Media, SingleSpeaker};
use talkbank_parser_tests::test_error::TestError;

/// The main tier the parser builds for one utterance, after the whole
/// fixture has been checked to report exactly `expected` (`&[]`: valid CHAT).
///
/// Some fixtures here are invalid ON PURPOSE (`hola@s amiga@s .` exists to be
/// E255), and each such row names its code, so a fixture cannot be invalid
/// by accident: the review of the first draft found exactly that shape.
fn main_tier(utterance: &str, languages: &str, expected: &[&str]) -> Result<MainTier, TestError> {
    let lines = format!("*CHI:\t{utterance}");
    SingleSpeaker {
        languages,
        options: None,
        media: Media::Undeclared,
        lines: &lines,
    }
    .main_tier(expected)
}

/// The same for an utterance carrying a bullet, which needs the `@Media`
/// header its timestamp indexes (E752 without one, since 2026-09-08).
fn timed_main_tier(utterance: &str) -> Result<MainTier, TestError> {
    let lines = format!("*CHI:\t{utterance}");
    SingleSpeaker {
        languages: "eng",
        options: None,
        media: Media::Declared,
        lines: &lines,
    }
    .main_tier(&[])
}

/// The same, in CA mode: `(word)` is an omission only under `@Options: CA`.
fn main_tier_ca(utterance: &str, expected: &[&str]) -> Result<MainTier, TestError> {
    let lines = format!("*CHI:\t{utterance}");
    SingleSpeaker {
        languages: "eng",
        options: Some("CA"),
        media: Media::Undeclared,
        lines: &lines,
    }
    .main_tier(expected)
}

// ── generate_wor_tier ───────────────────────────────────────────────────
//
// What the migration found here. The originals set `word.inline_bullet` on
// main-tier words and asserted `generate_wor_tier` copied it. No main-tier
// PARSE ever sets that field: on a main tier a bullet after a word is a
// separate `internal_bullet` ITEM. The field is set by the two `%wor` tier
// parsers, by JSON, by `Word::with_inline_bullet`, and by a consumer that
// times a main tier in memory before projecting it, which is how forced
// alignment writes every `%wor` tier. So the copy branch is a library
// contract no CHAT text reaches, and the originals stay in `talkbank-model`
// as its only pin, saying so. These assert what a PARSED main tier yields.
// The method's real-fixture coverage lives in
// `talkbank-parser/tests/integration/wor_alignment_regression.rs`.

// Test state single-speaker-admission: SingleSpeaker admits authored source held in memory into a
// parsed model with exactly the expected diagnostics; no file, clock, socket or process is
// involved.

/// A parsed main tier's words come out flat, and timing after a word is not
/// on the word.
///
/// The second assertion PINS CURRENT BEHAVIOUR rather than a ruled design: a
/// bullet the transcript places after a word is an `internal_bullet` item, so
/// the generated `%wor` carries none of it. That is information loss on the
/// roundtripped representation (a `%wor` written from timed words and read
/// back does not rebuild timed words), and nobody has adjudicated whether
/// `generate_wor_tier` should read the adjacent item. If that is changed, this
/// assertion is the one to delete, not to satisfy.
///
/// Also found while writing the fixture: until 2026-09-08 a bullet INSIDE
/// the main tier was timing evidence for neither E752 nor E544, so this
/// fixture was valid with no `@Media` and invalid with one. The maintainer
/// ruled that a timestamp is a timestamp wherever it sits (CLAN CHECK 112
/// agrees), so the two timed fixtures here declare the media they index.
/// Guards: Main inline timing does not manufacture per-word WOR bullets.
/// Kind: contract
/// Not a type: The parsed fixture carries its completed validation, and read-only methods borrow
///   that admitted model. The hello/world source places a separate internal bullet, whose
///   projection must retain two untimed lexical words.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn wor_tier_from_a_parsed_main_tier_has_flat_untimed_words() -> Result<(), TestError> {
    let main = timed_main_tier("hello \u{15}100_200\u{15} world .")?;
    let wor = main.generate_wor_tier();
    let words: Vec<&Word> = wor.words().collect();
    let texts: Vec<&str> = words.iter().map(|w| w.cleaned_text()).collect();
    assert_eq!(texts, ["hello", "world"]);
    assert!(
        words.iter().all(|w| w.inline_bullet.is_none()),
        "a main-tier parse puts timing in an `internal_bullet` item, never on the word"
    );
    Ok(())
}

/// A word inside an angle group is extracted, and nothing is duplicated.
///
/// The original assembled a bare `Group`, which no parser produces (`<hello>
/// hello .` is E316). `<...> [!]` is the parser-producible angle group and
/// takes the walker's `GroupRef::Angle` arm; `<...> [/]` would be a retrace
/// and take a different arm. The count is asserted, not just membership: a
/// walker that skipped the group would still contain `world`.
/// Guards: WOR generation flattens annotated lexical groups in order.
/// Kind: contract
/// Not a type: The parsed fixture carries its completed validation, and read-only methods borrow
///   that admitted model. The annotated hello group and following world require the authored
///   recursive projection order.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn wor_tier_extracts_words_from_groups() -> Result<(), TestError> {
    let main = timed_main_tier("<hello \u{15}50_150\u{15}> [!] world .")?;
    let texts: Vec<String> = main
        .generate_wor_tier()
        .words()
        .map(|w| w.cleaned_text().to_owned())
        .collect();
    assert_eq!(texts, ["hello", "world"]);
    Ok(())
}

/// The time of an untranscribed stretch is set on the main-tier marker and
/// comes out as the stretch's own `%wor` item, never as a word.
/// Guards: Main-tier xxx, yyy and www with no time generate the tier existing files have, byte
///   for byte. With a time set through the word-timing field each generates one slot of its own
///   kind carrying that time, which binds back to the same marker as a stretch of that kind.
/// Kind: journey
/// Not a type: The stretch is its own item and binding type and carries its kind, so nothing
///   here tells it from a word. Which written form a timed and an untimed marker produce, and
///   that the form reads back to the same stretch, are the bytes an aligner writes and are
///   decided only by generating.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn a_time_set_on_a_marker_generates_its_stretch_slot_and_binds_back() -> Result<(), TestError> {
    use talkbank_model::WriteChat;
    use talkbank_model::alignment::helpers::{TierDomain, WordItemMut, walk_words_mut};
    use talkbank_model::alignment::{
        WorSlotMembershipPolicy, WorTimingCorrespondence, corroborate_wor_timing,
    };
    use talkbank_model::model::{Bullet, UntranscribedStatus};

    let policy = WorSlotMembershipPolicy::FilteredLexicalV1;
    let mut main = main_tier("hello xxx yyy www world .", "eng", &[])?;
    assert_eq!(
        main.generate_wor_tier().to_chat_string(),
        "%wor:\thello world .",
        "an untimed marker generates no slot"
    );

    // The aligner's route: the mutable `%wor` walk, timing what the policy
    // names a stretch, each with its own interval.
    let mut start = 100;
    walk_words_mut(
        main.content.content.as_mut_slice(),
        Some(TierDomain::Wor),
        &mut |item| {
            if let WordItemMut::Word(word) = item
                && policy.is_untranscribed_stretch(word)
            {
                assert!(!policy.admits(word), "a marker is not a word slot");
                word.inline_bullet = Some(Bullet::new(
                    talkbank_model::Location::Unlocated,
                    start,
                    start + 100,
                ));
                start += 100;
            }
        },
    );
    let wor = main.generate_wor_tier();
    assert_eq!(
        wor.to_chat_string(),
        "%wor:\thello xxx \u{15}100_200\u{15} yyy \u{15}200_300\u{15} www \u{15}300_400\u{15} world ."
    );
    let words: Vec<&str> = wor.words().map(Word::cleaned_text).collect();
    assert_eq!(words, ["hello", "world"]);
    assert_eq!(wor.word_count(), 2);

    let bound = main
        .wor_projection()
        .bind_present_timing(&wor)
        .map_err(|drift| TestError::Failure(format!("{drift:?}")))?;
    assert_eq!(bound.slot_count().get(), 2);
    let WorTimingCorrespondence::Corroborated(bound) = corroborate_wor_timing(bound) else {
        return Err(TestError::Failure("generated tier must corroborate".into()));
    };
    let stretches: Vec<_> = bound
        .untranscribed_stretches()
        .iter()
        .map(|stretch| {
            (
                stretch.kind(),
                stretch.main_word().cleaned_text(),
                stretch
                    .interval()
                    .map(|interval| (interval.start().get(), interval.end().get())),
            )
        })
        .collect();
    assert_eq!(
        stretches,
        [
            (UntranscribedStatus::Unintelligible, "xxx", Some((100, 200))),
            (UntranscribedStatus::Phonetic, "yyy", Some((200, 300))),
            (UntranscribedStatus::Untranscribed, "www", Some((300, 400))),
        ]
    );
    Ok(())
}

// ── find_context_dependent_ca_omission ──────────────────────────────────

/// A CA omission inside a group is found, at the omission's OWN span.
///
/// The original compared against `Span::new(12, 18)`, a number it had
/// also written. Here the expected span is read off the parsed word.
/// Guards: CA omission lookup returns the grouped word's original location.
/// Kind: policy
/// Not a type: The parsed fixture carries its completed validation, and read-only methods borrow
///   that admitted model. The CA parenthesized word bytes still determine whether that nested item
///   is an omission.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn ca_omission_span_is_found_inside_a_group() -> Result<(), TestError> {
    let main = main_tier_ca("<(word)> [!] word .", &[])?;
    let omission = main
        .content
        .content
        .iter()
        .find_map(|item| {
            // `<...> [!]` is a group WITH a scoped annotation, a distinct
            // variant from the bare `Group` the original assembled; both hold
            // the same content and the walker descends into either.
            let UtteranceContent::AnnotatedGroup(annotated) = item else {
                return None;
            };
            annotated.inner.content.content.iter().find_map(|i| {
                let BracketedItem::Word(word) = i else {
                    return None;
                };
                Some(word.location)
            })
        })
        .ok_or_else(|| TestError::Failure("the group built no word".into()))?;
    assert_eq!(main.find_context_dependent_ca_omission(), Some(omission));
    Ok(())
}

/// A shortening-only word inside a replacement is found, at its own span.
/// Guards: Replacement shortening retains the omission location.
/// Kind: policy
/// Not a type: The parsed fixture carries its completed validation, and read-only methods borrow
///   that admitted model. The replacement spelling (lo) must select its source word despite E209
///   recovery policy.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn ca_omission_span_is_found_in_a_replacement_shortening() -> Result<(), TestError> {
    let main = main_tier("hello [: (lo)] .", "eng", &["E209"])?;
    let shortening = main
        .content
        .content
        .iter()
        .find_map(|item| {
            let UtteranceContent::ReplacedWord(replaced) = item else {
                return None;
            };
            replaced.replacement.words.first().map(|w| w.location)
        })
        .ok_or_else(|| TestError::Failure("the replacement built no word".into()))?;
    assert_eq!(main.find_context_dependent_ca_omission(), Some(shortening));
    Ok(())
}

// ── validate, the @s half ───────────────────────────────────────────────

// ── whole_utterance_language_switch_target ──────────────────────────────
//
// The predicate behind `chatter debug fix-s` and E255. Bug history
// (2026-05-06): it collected words through the MOR-domain walker, which
// skipped fillers, so `ballet@s , &~dang3 &~dang1 .` read as monolingual
// and was rewritten to `[- eng] ...`, putting E220 on the Cantonese tone
// fillers. The fix walks every word-bearing item; each case below is one
// filler shape that must refuse the rewrite unless it carries an explicit
// language.

fn target(text: &str, languages: &str, expected: &[&str]) -> Result<Option<String>, TestError> {
    let lines = format!("*CHI:\t{text}");
    let document = SingleSpeaker {
        languages,
        options: None,
        media: Media::Undeclared,
        lines: &lines,
    }
    .parsed(expected)?;
    let utterance = document
        .utterances()
        .next()
        .ok_or_else(|| TestError::Failure("source has no utterance".into()))?;
    Ok(utterance
        .main
        .whole_utterance_language_switch_target(document.language_declaration())
        .map(|target| target.language().as_str().to_owned()))
}

/// All-`@s`, default `yue`: `@s` resolves to the OTHER declared language.
/// Guards: Uniform shortcut markers resolve the other language and mixed words remain unswitched.
/// Kind: policy
/// Not a type: One parsed document owns the actual main tier and language declaration.
///   The explicit yue/eng and eng/spa bytes still decide shortcut resolution and exact E255
///   presence for uniform or mixed markers.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn uniform_at_s_resolves_to_the_other_language() -> Result<(), TestError> {
    for (text, languages, expected_codes, expected_target) in [
        ("ballet@s hello@s .", "yue, eng", &["E255"][..], Some("eng")),
        ("hola@s friend .", "eng, spa", &[][..], None),
    ] {
        assert_eq!(
            target(text, languages, expected_codes)?.as_deref(),
            expected_target
        );
    }
    Ok(())
}

/// The AliciaCan shape: a nonword filler with no language marker refuses.
/// Guards: An unmarked nonword prevents whole-utterance language rewriting.
/// Kind: policy
/// Not a type: One parsed document owns the actual main tier and language declaration.
///   The authored &~dang3 category participates in the switch decision and must veto its
///   surrounding shortcut-marked words.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn a_nonword_filler_without_a_marker_refuses() -> Result<(), TestError> {
    let target = target("ballet@s &~dang3 .", "yue, eng", &[])?;
    assert_eq!(target, None);
    Ok(())
}

/// An `&-` filler with no language marker refuses.
/// Guards: An unmarked filler prevents whole-utterance language rewriting.
/// Kind: policy
/// Not a type: One parsed document owns the actual main tier and language declaration.
///   The actual &-um lexical filler must veto the surrounding @s shortcut words.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn a_filler_without_a_marker_refuses() -> Result<(), TestError> {
    let target = target("dile@s &-um a@s .", "eng, spa", &[])?;
    assert_eq!(target, None);
    Ok(())
}

/// A phonological fragment with no language marker refuses.
/// Guards: An unmarked phonological fragment prevents a whole-utterance switch.
/// Kind: policy
/// Not a type: One parsed document owns the actual main tier and language declaration.
///   The actual &+fr spelling contributes to the switch decision despite its fragment
///   category.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn a_phonological_fragment_without_a_marker_refuses() -> Result<(), TestError> {
    let target = target("hola@s &+fr .", "eng, spa", &[])?;
    assert_eq!(target, None);
    Ok(())
}

/// A nonword filler INSIDE a retrace still counts: retracted content was
/// uttered.
/// Guards: Retracing does not hide an unmarked nonword from switch admission.
/// Kind: policy
/// Not a type: One parsed document owns the actual main tier and language declaration.
///   The actual retraced &~s group remains a veto to rewriting the later marked Spanish
///   words.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn a_retraced_nonword_without_a_marker_refuses() -> Result<(), TestError> {
    let target = target("<&~s> [///] el@s viernes@s .", "eng, spa", &[])?;
    assert_eq!(target, None);
    Ok(())
}

/// A filler carrying an explicit matching `@s:LANG` does not block the
/// rewrite.
/// Guards: A matching explicitly marked filler permits the whole-utterance switch.
/// Kind: policy
/// Not a type: One parsed document owns the actual main tier and language declaration.
///   The actual two @s:eng spellings must resolve eng even when the filler has a category
///   prefix.
/// State: [single-speaker-admission]
/// Concurrency: none
#[test]
fn a_filler_with_an_explicit_matching_language_accepts() -> Result<(), TestError> {
    let target = target("hello@s:eng &-um@s:eng .", "yue, eng", &["E255"])?;
    assert_eq!(target.as_deref(), Some("eng"));
    Ok(())
}
