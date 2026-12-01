//! Both parsers must preserve independently specified language marker meaning.
#![allow(clippy::unwrap_used)]
use talkbank_model::model::{LanguageCode, MultipleLanguageCodes, WordLanguageMarker, WriteChat};
use talkbank_model::{ChatParser, ErrorCollector, Location, Span};

/// Guards: Both backends preserve language-marker meaning source spelling and full word origin.
/// Kind: contract
/// Not a type: Word categories and language markers are closed shared variants and checked fragment
///   admission binds document origin before parsing. Actual suffix bytes exercise grammar
///   interpretation, authored code order, and the distinction between lexical text and its marker.
/// State: none
/// Concurrency: none
#[test]
fn word_language_markers_preserve_meaning_spelling_and_origin() {
    let code = |text: &str| LanguageCode::new(text).unwrap();
    let list =
        |texts: [&str; 2]| MultipleLanguageCodes::try_from(texts.map(code).to_vec()).unwrap();
    let cases = [
        ("@s", WordLanguageMarker::Shortcut),
        ("@s:und", WordLanguageMarker::Explicit(code("und"))),
        ("@s:eng", WordLanguageMarker::Explicit(code("eng"))),
        (
            "@s:eng+fra",
            WordLanguageMarker::Multiple(list(["eng", "fra"])),
        ),
        (
            "@s:eng&spa",
            WordLanguageMarker::Ambiguous(list(["eng", "spa"])),
        ),
    ];
    fn check(parser: &impl ChatParser, cases: &[(&str, WordLanguageMarker)]) {
        for (suffix, expected) in cases {
            for (base, cleaned) in [("café", "café"), ("hel:lo", "hello")] {
                let input = format!("{base}{suffix}");
                for offset in [0, 200] {
                    let errors = ErrorCollector::new();
                    let word = parser
                        .parse_word(&input, offset, &errors)
                        .into_option()
                        .unwrap();
                    assert_eq!(word.language_marker(), Some(expected), "{input}");
                    assert_eq!(word.to_chat_string(), input);
                    assert_eq!(word.cleaned_text(), cleaned, "{input}");
                    assert_eq!(
                        word.location,
                        Location::Located(Span::new(offset, offset + input.len()))
                    );
                    assert!(errors.is_empty(), "{input}");
                }
            }
        }
    }
    check(&crate::Re2cParser::new(), &cases);
    check(&talkbank_parser::TreeSitterParser::new().unwrap(), &cases);
}

/// Guards: Both backends preserve omission filler nonword and phonological-fragment categories.
/// Kind: contract
/// Not a type: Word categories and language markers are closed shared variants and checked fragment
///   admission binds document origin before parsing. The four exact prefix spellings at zero and
///   200 exercise public grammar selection and CHAT output.
/// State: none
/// Concurrency: none
#[test]
fn word_categories_preserve_meaning_spelling_and_origin() {
    use talkbank_model::WordCategory;
    let cases = [
        ("0is", WordCategory::Omission),
        ("&-um", WordCategory::Filler),
        ("&~gaga", WordCategory::Nonword),
        ("&+fr", WordCategory::PhonologicalFragment),
    ];
    fn check(parser: &impl ChatParser, cases: &[(&str, WordCategory)]) {
        for (input, expected) in cases {
            for offset in [0, 200] {
                let errors = ErrorCollector::new();
                let word = parser
                    .parse_word(input, offset, &errors)
                    .into_option()
                    .unwrap();
                assert_eq!(word.category(), Some(expected));
                assert_eq!(word.to_chat_string(), *input);
                assert_eq!(
                    word.location,
                    Location::Located(Span::new(offset, offset + input.len()))
                );
                assert!(errors.is_empty(), "{input}");
            }
        }
    }
    check(&crate::Re2cParser::new(), &cases);
    check(&talkbank_parser::TreeSitterParser::new().unwrap(), &cases);
}
