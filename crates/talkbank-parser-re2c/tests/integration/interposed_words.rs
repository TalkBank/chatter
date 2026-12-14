//! Interposed words retain ordinary word prefixes and suffixes.

use talkbank_model::{ChatParser, ErrorCollector, Terminator, UtteranceContent, WriteChat};

#[derive(Debug, Clone, Copy)]
enum Route {
    MainTier,
    Utterance,
}

fn check(parser: &impl ChatParser) {
    // The authored notation examples; each case is the file's one main tier.
    let cases: [(&str, &[&str]); 3] = [
        (
            include_str!("../../../../spec/notation/interposed-words/before-the-terminator.cha"),
            &["0is", "&-uh@i", "&~hmm@s:spa$n"],
        ),
        (
            include_str!("../../../../spec/notation/interposed-words/filler.cha"),
            &["&-uh"],
        ),
        (
            include_str!("../../../../spec/notation/interposed-words/lengthened-interjection.cha"),
            &["a:nda@i"],
        ),
    ];
    for (example, expected) in cases {
        let start = example.find("\n*").unwrap() + 1;
        let end = start + example[start..].find('\n').unwrap() + 1;
        let source = &example[start..end];
        for origin in [0, 59] {
            for route in [Route::MainTier, Route::Utterance] {
                let errors = ErrorCollector::new();
                let main = match route {
                    Route::MainTier => parser
                        .parse_main_tier(source, origin, &errors)
                        .into_option(),
                    Route::Utterance => parser
                        .parse_utterance(source, origin, &errors)
                        .into_option()
                        .map(|utterance| utterance.into_tiers().main),
                }
                .unwrap_or_else(|| panic!("{route:?} origin {origin}: {:?}", errors.to_vec()));
                assert!(
                    errors.to_vec().is_empty(),
                    "{route:?}: {:?}",
                    errors.to_vec()
                );
                let events: Vec<_> = main
                    .content
                    .content
                    .iter()
                    .filter_map(|item| {
                        let UtteranceContent::OtherSpokenEvent(event) = item else {
                            return None;
                        };
                        Some(event)
                    })
                    .collect();
                assert_eq!(
                    events
                        .iter()
                        .map(|event| event.word().raw_text())
                        .collect::<Vec<_>>(),
                    expected,
                    "{route:?} origin {origin}"
                );
                for event in events {
                    let span = event.location.span().unwrap();
                    assert_eq!(
                        &source[span.start() - origin..span.end() - origin],
                        event.to_chat_string(),
                        "{route:?} event source"
                    );
                }
                let Some(Terminator::Period { location }) = main.content.ending.terminator() else {
                    panic!("{route:?}: interposed word consumed the utterance terminator");
                };
                let span = location.span().unwrap();
                assert_eq!(&source[span.start() - origin..span.end() - origin], ".");
            }
        }
    }
}

/// Guards: interposed words retain all authored prefixes suffixes source spans and final period
/// Kind: contract
/// Not a type: `OtherSpokenEvent` owns the typed word with its category/suffix, and closed Route
///   chooses native main-tier versus utterance admission. Actual source parsing must preserve
///   lexical structure without consuming the terminator.
/// State: none
/// Concurrency: none
#[test]
fn authored_interposed_word_prefixes_and_suffixes_retain_their_source() {
    check(&talkbank_parser_re2c::Re2cParser::new());
    check(&talkbank_parser::TreeSitterParser::new().unwrap());
}
