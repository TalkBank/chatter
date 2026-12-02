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

//! Boundary test for the extracted number-normalization utility.
//!
//! Any CHAT generator (format converters, ASR pipelines, external
//! tools) that emits digit-bearing content needs to spell digits out so the
//! output satisfies E220. This is the general core of what was the batchalign
//! ASR post-processor's `expand_number`, now a chatter utility.

/// The reading as text (its words with one space between them), or the
/// token unchanged when Chatter has no reading of it: the spellings below
/// are pinned word for word through it.
fn expanded(token: &str, lang: &str) -> String {
    talkbank_transform::num_words::expand_number(token, lang)
        .map_or_else(|_| token.to_owned(), |spoken| spoken.to_string())
}

/// Unsupported composition must not partially rewrite a caller's token.
/// Guards: Table-only languages preserve unsupported whole numeric expressions.
/// Kind: policy
/// Not a type: Language and script selection are closed where known, and SupportedOrdinal
///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot establish
///   the dictionary spelling or language policy. French German and unknown-language overflow
///   currency dash em-dash and hyphenated tokens must survive without partial numeric expansion.
/// State: none
/// Concurrency: none
#[test]
fn table_only_languages_preserve_unsupported_tokens() {
    assert_eq!(expanded("10000", "fra"), "dix mille");
    for language in ["fra", "deu", "xxx"] {
        for token in [
            "100000",
            "$100000",
            "100000€",
            "5-100000",
            "5\u{2014}100000",
            "100000-year-old",
        ] {
            assert_eq!(expanded(token, language), token, "{language}: {token}");
        }
    }
    assert_eq!(expanded("5-6", "fra"), "cinq six");
    assert_eq!(expanded("$5", "fra"), "cinq dollars");
}

/// Authored spellings; suffix recognition normalizes compatibility inputs.
/// Guards: Dutch ordinal suffixes select authored complete lexical forms.
/// Kind: policy
/// Not a type: Language and script selection are closed where known, and SupportedOrdinal
///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot establish
///   the dictionary spelling or language policy. Nineteen ranks with four suffixes and three
///   language casings must retain their expected spellings including diaeresis and leading-zero
///   input.
/// State: none
/// Concurrency: none
#[test]
fn dutch_ordinals_render_authored_words_at_the_public_boundary() {
    for (rank, expected) in [
        (1, "eerste"),
        (2, "tweede"),
        (3, "derde"),
        (8, "achtste"),
        (12, "twaalfde"),
        (18, "achttiende"),
        (19, "negentiende"),
        (20, "twintigste"),
        (22, "tweeëntwintigste"),
        (29, "negenentwintigste"),
        (33, "drieëndertigste"),
        (100, "honderdste"),
        (101, "honderdeerste"),
        (102, "honderdtweede"),
        (108, "honderdachtste"),
        (117, "honderdzeventiende"),
        (200, "tweehonderdste"),
        (999, "negenhonderdnegenennegentigste"),
        (1000, "duizendste"),
    ] {
        for suffix in ["e", "de", "ste", "ᵉ"] {
            let token = format!("{rank}{suffix}");
            for lang in ["nld", "NLD", "Nld"] {
                assert_eq!(expanded(&token, lang), expected, "{lang}: {token}");
            }
        }
        assert_eq!(expanded(expected, "nld"), expected);
    }
    assert_eq!(expanded("00029e", "nld"), "negenentwintigste");
}

/// Rejection preserves the complete spelling; it is not CHAT admission.
/// Guards: Dutch ordinal recognition requires a supported complete ASCII token.
/// Kind: boundary
/// Not a type: Language and script selection are closed where known, and SupportedOrdinal
///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot establish
///   the dictionary spelling or language policy. Zero overflow mixed text punctuation Unicode
///   digits whitespace and other-language suffix inputs must remain unchanged.
/// State: none
/// Concurrency: none
#[test]
fn dutch_ordinal_recognition_is_whole_token_ascii_and_bounded() {
    for token in [
        "0e",
        "0de",
        "1001e",
        "65536e",
        "999999999999999999999999999999e",
        "abc29e",
        "29extra",
        "29steabc",
        "29°",
        "29.e",
        "29e.",
        "-29e",
        "3.14e",
        "29e-dag",
        "29E",
        "29DE",
        "29STE",
        "２９e",
        "٢٩e",
        " 29e",
        "29e ",
    ] {
        assert_eq!(expanded(token, "nld"), token, "{token}");
    }
    for lang in ["eng", "por", "fra", "spa", "deu", "xxx"] {
        for suffix in ["e", "de", "ste", "ᵉ"] {
            let token = format!("29{suffix}");
            assert_eq!(expanded(&token, lang), token, "{lang}: {token}");
        }
    }
}

/// Every supported rank is rendered; existing cardinal/currency policy stays.
/// Guards: Dutch ordinal composition covers its domain alongside cardinal policy.
/// Kind: policy
/// Not a type: Language and script selection are closed where known, and SupportedOrdinal
///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot establish
///   the dictionary spelling or language policy. Every rank one through one thousand must render
///   alphabetic equivalent suffix forms and retain the seven authored cardinal or compound outputs.
/// State: none
/// Concurrency: none
#[test]
fn dutch_ordinal_domain_is_complete_without_changing_cardinals() {
    for rank in 1..=1000 {
        let canonical = expanded(&format!("{rank}e"), "nld");
        assert!(
            canonical.chars().all(char::is_alphabetic),
            "{rank}: {canonical}"
        );
        for suffix in ["de", "ste", "ᵉ"] {
            assert_eq!(expanded(&format!("{rank}{suffix}"), "nld"), canonical);
        }
    }
    for (token, expected) in [
        ("22", "tweeëntwintig"),
        ("100", "honderd"),
        ("1000", "duizend"),
        ("101", "101"),
        ("21-22", "eenentwintig tweeëntwintig"),
        ("$22", "tweeëntwintig dollars"),
        ("22-dagen", "tweeëntwintig-dagen"),
    ] {
        assert_eq!(expanded(token, "nld"), expected);
    }
}

/// Guards: A reading is words, not text: compounds and phrases come back as separate words, a
///   hyphen compound keeps its rest on the last word, and a number held as a value reads as the
///   same words as its written token, ordinals included (spaced, `twenty first`); a reading
///   Chatter has not decided (a Spanish ordinal, an unknown language) is refused, not guessed.
/// Kind: contract
/// Not a type: `SpokenNumber` holds admitted `WordText` and `Numeral` closes what is read, but which
///   words a value reads as is lexical policy, and that the token and value routes agree is a
///   property of two entry points over shared composers.
/// State: none
/// Concurrency: none
#[test]
fn readings_are_words_and_a_value_reads_as_its_written_token() {
    use talkbank_model::model::LanguageCode;
    use talkbank_transform::num_words::{NoSpokenReading, Numeral, expand_number, spell_number};

    let words = |token: &str, lang: &str| -> Vec<String> {
        expand_number(token, lang)
            .expect("a decided reading")
            .words()
            .iter()
            .map(|word| word.to_string())
            .collect()
    };
    assert_eq!(words("42", "eng"), ["forty", "two"]);
    assert_eq!(words("21st", "eng"), ["twenty", "first"]);
    assert_eq!(words("1950s", "eng"), ["nineteen", "fifties"]);
    assert_eq!(words("$12", "eng"), ["twelve", "dollars"]);
    assert_eq!(words("21-year-old", "eng"), ["twenty", "one-year-old"]);
    assert_eq!(words("10000", "fra"), ["dix", "mille"]);
    assert_eq!(words("42", "zho"), ["四十二"]);
    assert_eq!(expand_number("hello", "eng"), Err(NoSpokenReading));
    assert_eq!(expand_number("42", "xxx"), Err(NoSpokenReading));

    let language = |code: &str| LanguageCode::new(code).expect("a language code");
    for (numeral, token, lang) in [
        (Numeral::Cardinal(0), "0", "eng"),
        (Numeral::Cardinal(21), "21", "eng"),
        (Numeral::Cardinal(1234), "1234", "eng"),
        (Numeral::Ordinal(1), "1st", "eng"),
        (Numeral::Ordinal(21), "21st", "eng"),
        (Numeral::Ordinal(100), "100th", "eng"),
        (Numeral::Ordinal(101), "101st", "eng"),
        (Numeral::Ordinal(9999), "9999th", "eng"),
        (Numeral::Cardinal(13), "13", "spa"),
        (Numeral::Ordinal(29), "29e", "nld"),
        (Numeral::Ordinal(1000), "1000e", "nld"),
    ] {
        assert_eq!(
            spell_number(numeral, &language(lang)),
            expand_number(token, lang),
            "{numeral:?} {lang}"
        );
    }
    assert_eq!(
        spell_number(Numeral::Ordinal(21), &language("eng"))
            .expect("an English ordinal")
            .to_string(),
        "twenty first"
    );
    for (numeral, lang) in [
        (Numeral::Ordinal(10_000), "eng"),
        (Numeral::Ordinal(3), "spa"),
        (Numeral::Ordinal(0), "nld"),
        (Numeral::Ordinal(1001), "nld"),
        (Numeral::Cardinal(42), "xxx"),
    ] {
        assert_eq!(
            spell_number(numeral, &language(lang)),
            Err(NoSpokenReading),
            "{numeral:?} {lang}"
        );
    }
}
