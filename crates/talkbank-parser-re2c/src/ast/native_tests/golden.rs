//! Golden tests for main tier parsing.
//!
//! Test inputs from this repo:
//! - `spec/notation/`
//! - `corpus/reference/content/`
//! - `grammar/test/corpus/main_tier/`

use crate::ast::*;
use crate::token::Token;
use talkbank_model::{Terminator, WordCategory};

// ── Simple utterances ───────────────────────────────────────────

// Test state talkbank-parser-re2c-golden-parse-state: none, compiled literal/reference bytes and
// local parser/model observations only

/// Guards: A simple main tier retains speaker, one content item and a period.
/// Kind: boundary
/// Not a type: Native and shared parser values retain source-bound words and closed content
///   variants. The exhaustive terminator admission matrix owns the removed duplicate spelling
///   controls. The CHI/hello source independently fixes the native utterance shape.
/// State: [talkbank-parser-re2c-golden-parse-state]
/// Concurrency: none
#[test]
fn simple_utterance() {
    let mt = super::ast_main_tier("*CHI:\thello .\n").unwrap();
    assert!(matches!(mt.speaker, Token::Speaker("CHI")));
    assert_eq!(mt.tier_body.contents.len(), 1);
    assert!(matches!(
        mt.tier_body.ending,
        MainTierEnding::Terminated {
            terminator: Terminator::Period { .. },
            ..
        }
    ));
}

/// Guards: A two-word main tier retains both native content items.
/// Kind: boundary
/// Not a type: Native and shared parser values retain source-bound words and closed content
///   variants. The exhaustive terminator admission matrix owns the removed duplicate spelling
///   controls. The hello/world source must produce cardinality two at native admission.
/// State: [talkbank-parser-re2c-golden-parse-state]
/// Concurrency: none
#[test]
fn multi_word() {
    let mt = super::ast_main_tier("*CHI:\thello world .\n").unwrap();
    assert_eq!(mt.tier_body.contents.len(), 2);
}

// ── Terminators ─────────────────────────────────────────────────

/// Guards: A CA-ending main tier can retain content with an absent terminator.
/// Kind: policy
/// Not a type: Native and shared parser values retain source-bound words and closed content
///   variants. The exhaustive terminator admission matrix owns the removed duplicate spelling
///   controls. The rising-to-high Unicode arrow control must preserve lexical content and choose
///   None for its terminator.
/// State: [talkbank-parser-re2c-golden-parse-state]
/// Concurrency: none
#[test]
fn terminator_optional() {
    // Terminator is optional per grammar.js
    let mt = super::ast_main_tier("*SPK:\trising to high \u{21D7}\n").unwrap();
    assert!(!mt.tier_body.contents.is_empty());
    assert!(matches!(mt.tier_body.ending, MainTierEnding::Unterminated));
}

// ── Word features ───────────────────────────────────────────────

/// Guards: Native compound parsing retains its joining marker.
/// Kind: boundary
/// Not a type: Native and shared parser values retain source-bound words and closed content
///   variants. The exhaustive terminator admission matrix owns the removed duplicate spelling
///   controls. The I/want/ice+cream source fixes three words and the final compound body.
/// State: [talkbank-parser-re2c-golden-parse-state]
/// Concurrency: none
#[test]
fn compound_word() {
    let mt = super::ast_main_tier("*CHI:\tI want ice+cream .\n").unwrap();
    let words: Vec<_> = mt
        .tier_body
        .contents
        .iter()
        .filter_map(|c| {
            let ContentItem::Word(w) = c else {
                return None;
            };
            Some(w)
        })
        .collect();
    assert_eq!(words.len(), 3);
    assert!(
        words[2]
            .body()
            .iter()
            .any(|b| matches!(b, WordBodyItem::CompoundMarker(_)))
    );
}

/// Guards: Native word parsing retains its attached form marker.
/// Kind: boundary
/// Not a type: Native and shared parser values retain source-bound words and closed content
///   variants. The exhaustive terminator admission matrix owns the removed duplicate spelling
///   controls. The mama@f source must expose the first word's form marker after admission.
/// State: [talkbank-parser-re2c-golden-parse-state]
/// Concurrency: none
#[test]
fn word_with_form_marker() {
    let mt = super::ast_main_tier("*MOT:\tmama@f is here .\n").unwrap();
    let words: Vec<_> = mt
        .tier_body
        .contents
        .iter()
        .filter_map(|c| {
            let ContentItem::Word(w) = c else {
                return None;
            };
            Some(w)
        })
        .collect();
    assert!(
        words[0].form_marker().is_some(),
        "expected form marker on first word"
    );
}

/// Guards: Native word parsing retains the counted lengthening run.
/// Kind: boundary
/// Not a type: Native and shared parser values retain source-bound words and closed content
///   variants. The exhaustive terminator admission matrix owns the removed duplicate spelling
///   controls. The `no::` source independently specifies a run count of two.
/// State: [talkbank-parser-re2c-golden-parse-state]
/// Concurrency: none
#[test]
fn word_with_lengthening() {
    let mt = super::ast_main_tier("*CHI:\tno:: .\n").unwrap();
    let words: Vec<_> = mt
        .tier_body
        .contents
        .iter()
        .filter_map(|c| {
            let ContentItem::Word(w) = c else {
                return None;
            };
            Some(w)
        })
        .collect();
    assert!(
        words[0]
            .body()
            .iter()
            .any(|b| matches!(b, WordBodyItem::Lengthening(run) if run.count().get() == 2))
    );
}

/// Guards: Native parsing preserves a filler's category.
/// Kind: boundary
/// Not a type: Native and shared parser values retain source-bound words and closed content
///   variants. The exhaustive terminator admission matrix owns the removed duplicate spelling
///   controls. The &-um source must select `WordCategory::Filler` before the following lexical words.
/// State: [talkbank-parser-re2c-golden-parse-state]
/// Concurrency: none
#[test]
fn filler_word() {
    let mt = super::ast_main_tier("*CHI:\t&-um I want cookies .\n").unwrap();
    let words: Vec<_> = mt
        .tier_body
        .contents
        .iter()
        .filter_map(|c| {
            let ContentItem::Word(w) = c else {
                return None;
            };
            Some(w)
        })
        .collect();
    assert!(
        matches!(words[0].category(), Some(WordCategory::Filler)),
        "expected filler category on first word"
    );
}

/// Guards: Native event parsing preserves an event content item.
/// Kind: boundary
/// Not a type: Native and shared parser values retain source-bound words and closed content
///   variants. The exhaustive terminator admission matrix owns the removed duplicate spelling
///   controls. The &=laughs source must select Event instead of a lexical word.
/// State: [talkbank-parser-re2c-golden-parse-state]
/// Concurrency: none
#[test]
fn event_happening() {
    let mt = super::ast_main_tier("*CHI:\t&=laughs .\n").unwrap();
    let has_event = mt
        .tier_body
        .contents
        .iter()
        .any(|c| matches!(c, ContentItem::Event(..)));
    assert!(has_event, "got {:?}", mt.tier_body.contents);
}

// ── Annotations ─────────────────────────────────────────────────

/// Guards: A word retrace remains a native retrace item.
/// Kind: boundary
/// Not a type: Native and shared parser values retain source-bound words and closed content
///   variants. The exhaustive terminator admission matrix owns the removed duplicate spelling
///   controls. The the-the partial retrace source must retain the retrace production.
/// State: [talkbank-parser-re2c-golden-parse-state]
/// Concurrency: none
#[test]
fn retracing_annotation() {
    let mt = super::ast_main_tier("*CHI:\tthe the [/] dog .\n").unwrap();
    let has_retrace = mt
        .tier_body
        .contents
        .iter()
        .any(|c| matches!(c, ContentItem::Retrace(_)));
    assert!(has_retrace, "got {:?}", mt.tier_body.contents);
}

/// Guards: A word explanation remains attached to its source word.
/// Kind: boundary
/// Not a type: Native and shared parser values retain source-bound words and closed content
///   variants. The exhaustive terminator admission matrix owns the removed duplicate spelling
///   controls. The [= the cookie] bytes must become `ContentAnnotation::Explanation`.
/// State: [talkbank-parser-re2c-golden-parse-state]
/// Concurrency: none
#[test]
fn explanation_annotation() {
    let mt = super::ast_main_tier("*CHI:\tit [= the cookie] .\n").unwrap();
    let has = mt.tier_body.contents.iter().any(|c| {
        matches!(c, ContentItem::Word(w) if w.annotations().iter().any(|a| {
            matches!(
                a.annotation(),
                talkbank_model::ContentAnnotation::Explanation(_)
            )
        }))
    });
    assert!(has, "got {:?}", mt.tier_body.contents);
}

/// Guards: A pause remains a separate native content item.
/// Kind: boundary
/// Not a type: Native and shared parser values retain source-bound words and closed content
///   variants. The exhaustive terminator admission matrix owns the removed duplicate spelling
///   controls. The I/(.)/want/cookies source must select Pause among its lexical neighbors.
/// State: [talkbank-parser-re2c-golden-parse-state]
/// Concurrency: none
#[test]
fn pause_in_utterance() {
    let mt = super::ast_main_tier("*CHI:\tI (.) want cookies .\n").unwrap();
    let has_pause = mt
        .tier_body
        .contents
        .iter()
        .any(|c| matches!(c, ContentItem::Pause(_)));
    assert!(has_pause, "got {:?}", mt.tier_body.contents);
}

// ── Linkers ─────────────────────────────────────────────────────

/// Guards: File and fragment linkers preserve kinds, order and exact original spellings.
/// Kind: contract
/// Not a type: Native and shared parser values retain source-bound words and closed content
///   variants. The exhaustive terminator admission matrix owns the removed duplicate spelling
///   controls. Three compiled reference sources, origins zero/37 and seven observed spellings
///   independently constrain source slices and serialized linker values.
/// State: [talkbank-parser-re2c-golden-parse-state]
/// Concurrency: none
#[test]
fn linker_admission_preserves_reference_kinds_order_and_source_locations() {
    use talkbank_model::{ChatParser, ErrorCollector, WriteChat};
    let parser = crate::Re2cParser::new();
    let mut spellings = std::collections::BTreeSet::new();
    for source in [
        include_str!("../../../../../corpus/reference/content/linkers.cha"),
        include_str!("../../../../../corpus/reference/content/linkers-multiple.cha"),
        include_str!("../../../../../corpus/reference/ca/intonation.cha"),
    ] {
        for origin in [0, 37] {
            let errors = ErrorCollector::new();
            let file = parser
                .parse_chat_file(source, origin, &errors)
                .into_option()
                .unwrap();
            assert!(!errors.has_errors(), "{:?}", errors.to_vec());
            for utterance in file
                .utterances()
                .filter(|utterance| !utterance.main.content.linkers.is_empty())
            {
                let main = &utterance.main;
                let span = main.location.span().unwrap();
                let input = &source[span.start() - origin..span.end() - origin];
                let errors = ErrorCollector::new();
                let fragment = parser
                    .parse_main_tier(input, span.start(), &errors)
                    .into_option()
                    .unwrap();
                assert!(!errors.has_errors(), "{:?}", errors.to_vec());
                assert_eq!(fragment.content.linkers, main.content.linkers);
                for linker in &main.content.linkers {
                    let span = linker.location.span().unwrap();
                    let spelling = linker.to_chat_string();
                    assert_eq!(
                        &source[span.start() - origin..span.end() - origin],
                        spelling
                    );
                    spellings.insert(spelling);
                }
            }
        }
    }
    assert_eq!(
        spellings,
        ["+<", "++", "+^", "+\"", "+,", "+≈", "+≋"]
            .into_iter()
            .map(String::from)
            .collect()
    );
}

// ── Postcodes ───────────────────────────────────────────────────

/// Guards: Postcodes after a period remain separate ordered entries.
/// Kind: boundary
/// Not a type: Native and shared parser values retain source-bound words and closed content
///   variants. The exhaustive terminator admission matrix owns the removed duplicate spelling
///   controls. The bch/foo source must preserve two postcodes alongside the period terminator.
/// State: [talkbank-parser-re2c-golden-parse-state]
/// Concurrency: none
#[test]
fn postcodes_after_terminator() {
    let mt = super::ast_main_tier("*CHI:\thello . [+ bch] [+ foo]\n").unwrap();
    let MainTierEnding::Terminated {
        terminator,
        postcodes,
    } = mt.tier_body.ending
    else {
        panic!("a period terminator was written");
    };
    assert!(matches!(terminator, Terminator::Period { .. }));
    assert_eq!(postcodes.len(), 2, "got {postcodes:?}");
}

// ── Groups ──────────────────────────────────────────────────────

/// Guards: A grouped complete retrace retains its group identity.
/// Kind: boundary
/// Not a type: Native and shared parser values retain source-bound words and closed content
///   variants. The exhaustive terminator admission matrix owns the removed duplicate spelling
///   controls. The angle-bracket I-want source must reach a group Retrace before I-need-cookies.
/// State: [talkbank-parser-re2c-golden-parse-state]
/// Concurrency: none
#[test]
fn angle_bracket_group() {
    // <I want> [//] is a group retrace (complete), not a plain group
    let mt = super::ast_main_tier("*CHI:\t<I want> [//] I need cookies .\n").unwrap();
    let has_retrace = mt.tier_body.contents.iter().any(|c| {
        matches!(
            c,
            ContentItem::Retrace(Retrace {
                body: RetraceBody::Enclosed(..),
                ..
            })
        )
    });
    assert!(has_retrace, "got {:?}", mt.tier_body.contents);
}
