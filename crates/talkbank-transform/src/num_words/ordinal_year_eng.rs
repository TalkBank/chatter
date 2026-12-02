//! English ordinal + year + decade expansion. The authored generation
//! controls and their acceptance contract are documented in
//! `book/src/contributing/testing.md`.
//!
//! Only English realistically hits these modes: ordinal and decade tokens are
//! detected via English-style suffixes (`"3rd"`, `"1950s"`), so non-English
//! text never reaches this module.
//!
//! Lexical forms were cross-validated against `num2words` for ordinals 0-1234
//! and years 1900-2100. CHAT departs from that prose style in two ways, both
//! because the output is a spoken word sequence: ordinals omit prose commas,
//! and compound numbers are written with a space (`twenty five`, `twenty
//! first`) rather than a hyphen (see [`tens_and_units`]). The retained fixture
//! records that CHAT policy (`data/eng_ordinal_year_fixtures.json`).
//!
//! Every cardinal word here comes from [`english_cardinal`], the `eng` table's
//! composer; this module owns only the ordinal words and the year and decade
//! shapes. Each composer returns `None` only if that table lacks a word.

use super::english_cardinal::{english_cardinal, tens_and_units};
use talkbank_model::{WordTextLiteral, word_text};

use super::spoken::SpokenNumber;

/// Irregular ordinal forms for 0-19; index N is the ordinal of N.
const ORDINAL_0_19: [WordTextLiteral; 20] = [
    word_text!("zeroth"),
    word_text!("first"),
    word_text!("second"),
    word_text!("third"),
    word_text!("fourth"),
    word_text!("fifth"),
    word_text!("sixth"),
    word_text!("seventh"),
    word_text!("eighth"),
    word_text!("ninth"),
    word_text!("tenth"),
    word_text!("eleventh"),
    word_text!("twelfth"),
    word_text!("thirteenth"),
    word_text!("fourteenth"),
    word_text!("fifteenth"),
    word_text!("sixteenth"),
    word_text!("seventeenth"),
    word_text!("eighteenth"),
    word_text!("nineteenth"),
];

/// Tens-only ordinals (20, 30, ..., 90). Index N is the ordinal of
/// (N + 2) * 10: the composer reaches this table only from 20 up (below 20
/// is [`ORDINAL_0_19`]), so no entry stands for 0 or 10.
const ORDINAL_TENS_MULTIPLE: [WordTextLiteral; 8] = [
    word_text!("twentieth"),
    word_text!("thirtieth"),
    word_text!("fortieth"),
    word_text!("fiftieth"),
    word_text!("sixtieth"),
    word_text!("seventieth"),
    word_text!("eightieth"),
    word_text!("ninetieth"),
];

/// An ordinal within the composer's supported range; rejection preserves input.
#[derive(Clone, Copy)]
pub(super) struct SupportedOrdinal(u16);

impl SupportedOrdinal {
    pub(super) fn admit(value: u64) -> Option<Self> {
        (value < 10_000).then_some(Self(value as u16))
    }
}

/// English ordinal: 0..=9999, with British-style conjunctions and no prose commas.
///
/// Composition rule:
/// - 0-19: irregular table lookup
/// - 20-99: tens-multiple ordinal OR [`tens_and_units`] of the cardinal tens
///   word and the units ordinal (`twenty first`)
/// - 100-999: the cardinal `N00` (`two hundred`) then either `"th"` (for
///   `N00`) or `" and "` + sub-100 ordinal
/// - 1000-9999: same shape with the cardinal `N000`
pub(super) fn expand_ordinal_eng(SupportedOrdinal(n): SupportedOrdinal) -> Option<SpokenNumber> {
    if n < 20 {
        return Some(SpokenNumber::word(ORDINAL_0_19[n as usize]));
    }
    if n < 100 {
        let tens = n / 10;
        let ones = (n % 10) as usize;
        if ones == 0 {
            // `n` is 20 to 99 here, so `tens` is 2 to 9.
            return Some(SpokenNumber::word(ORDINAL_TENS_MULTIPLE[tens as usize - 2]));
        }
        return Some(tens_and_units(
            english_cardinal(u64::from(tens * 10))?,
            SpokenNumber::word(ORDINAL_0_19[ones]),
        ));
    }
    // Admission bounds the head; each remainder stays admitted.
    let (head, remainder) = if n < 1000 {
        (english_cardinal(u64::from(n / 100 * 100))?, n % 100)
    } else {
        (english_cardinal(u64::from(n / 1000 * 1000))?, n % 1000)
    };
    if remainder == 0 {
        // `one hundred` becomes `one hundredth`: only the last word changes.
        return head.respell_last(|last| format!("{last}th"));
    }
    // Below a hundred the remainder follows `and` (`one hundred and first`);
    // a remainder of hundreds follows the head directly.
    let head = if remainder < 100 {
        head.then(SpokenNumber::word(word_text!("and")))
    } else {
        head
    };
    Some(head.then(expand_ordinal_eng(SupportedOrdinal(remainder))?))
}

/// A year inside the lexical composer's supported domain.
struct SupportedYear(u16);

impl SupportedYear {
    fn admit(n: u64) -> Option<Self> {
        (1100..=2999).contains(&n).then_some(Self(n as u16))
    }
}

enum Decade {
    Shorthand(u8),
    FullYear(SupportedYear),
}

/// Only admitted multiples of ten can reach decade inflection.
pub(super) struct SupportedDecade(Decade);

impl SupportedDecade {
    pub(super) fn admit(n: u64) -> Option<Self> {
        if !n.is_multiple_of(10) {
            return None;
        }
        let decade = if n <= 90 {
            Decade::Shorthand(n as u8)
        } else {
            Decade::FullYear(SupportedYear::admit(n)?)
        };
        Some(Self(decade))
    }
}

/// English year-form: `1950 → "nineteen fifty"`, `2007 → "two
/// thousand and seven"`, `2010 → "twenty ten"`. Mirrors
/// `num2words(n, to="year", lang="en")` for 4-digit years
/// 1100-2999. Unsupported years cannot enter composition.
fn expand_year_eng(SupportedYear(n): SupportedYear) -> Option<SpokenNumber> {
    let century = u64::from(n / 100);
    let two_low = u64::from(n % 100);

    // Special cases for 2000-2009: "two thousand", "two thousand and one"
    if century == 20 && two_low < 10 {
        let thousand = english_cardinal(2000)?;
        if two_low == 0 {
            return Some(thousand);
        }
        return Some(
            thousand
                .then(SpokenNumber::word(word_text!("and")))
                .then(english_cardinal(two_low)?),
        );
    }

    // 1900, 2100: "<century> hundred"
    if two_low == 0 {
        return Some(english_cardinal(century)?.then(SpokenNumber::word(word_text!("hundred"))));
    }

    // Default: "<century-pair> <decade-pair>"
    Some(english_cardinal(century)?.then(english_cardinal(two_low)?))
}

/// English decade: `1950s → "nineteen fifties"`, `80s → "eighties"`.
/// Composes year-form for 4-digit, then pluralizes the trailing
/// decade word per English rule (`-y` → `-ies`, otherwise `-s`).
pub(super) fn expand_decade_eng(SupportedDecade(decade): SupportedDecade) -> Option<SpokenNumber> {
    // Decade separates supported full years from the bounded shorthand
    // cardinals (multiples of ten up to ninety). Only the last word is
    // inflected (`nineteen fifty` becomes `nineteen fifties`).
    let phrase = match decade {
        Decade::FullYear(year_input) => expand_year_eng(year_input)?,
        Decade::Shorthand(n) => english_cardinal(u64::from(n))?,
    };
    phrase.respell_last(|last| match last.strip_suffix('y') {
        Some(stem) => format!("{stem}ies"),
        None => format!("{last}s"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    /// Guards: English decade admission preserves unsupported complete source tokens.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. Unaligned out-of-range and
    ///   overflowing decades must pass through while supported zero-padded spellings render their
    ///   selected plural forms.
    /// State: none
    /// Concurrency: none
    #[test]
    fn decade_admission_preserves_unsupported_spelling_at_the_public_boundary() {
        for input in [
            "1s",
            "21s",
            "99s",
            "100s",
            "1090s",
            "1101s",
            "2001s",
            "2991s",
            "3000s",
            "00021s",
            "02001s",
            "0100s",
            "03000s",
            "18446744073709551615s",
        ] {
            assert_eq!(crate::num_words::expanded(input, "eng"), input);
        }
        // Raw strings, not CHAT fixtures: initial zero is CHAT omission syntax.
        for (input, expected) in [
            ("0s", "zeros"),
            ("000s", "zeros"),
            ("01950s", "nineteen fifties"),
        ] {
            assert_eq!(crate::num_words::expanded(input, "eng"), expected);
        }
    }

    #[derive(Deserialize)]
    struct Fixtures {
        ordinal: std::collections::BTreeMap<String, String>,
        year: std::collections::BTreeMap<String, String>,
    }

    fn load_fixtures() -> Fixtures {
        let raw = include_str!("../../data/eng_ordinal_year_fixtures.json");
        serde_json::from_str(raw).expect("parse fixture")
    }

    /// Check the retained lexical fixture, including the reviewed CHAT
    /// punctuation policy rather than general-purpose prose-format parity.
    /// Guards: English ordinal output follows the retained CHAT spelling artifact.
    /// Kind: contract
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. Every embedded ordinal fixture key
    ///   must render its authored lexical value after numeric domain admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn ordinals_match_chat_spelling_fixture() {
        let f = load_fixtures();
        for (k, expected) in &f.ordinal {
            let n: u64 = k.parse().expect("numeric key");
            let actual = expand_ordinal_eng(SupportedOrdinal::admit(n).expect("supported fixture"))
                .map(|spoken| spoken.to_string());
            assert_eq!(
                actual.as_ref(),
                Some(expected),
                "ordinal({n}), actual: {actual:?}, CHAT spelling: {expected:?}"
            );
        }
    }

    /// Same cross-check for year forms over 1900-2100.
    /// Guards: English year output follows the retained CHAT spelling artifact.
    /// Kind: contract
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. Every embedded year fixture key must
    ///   render its retained CHAT spelling after supported-year admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn years_match_chat_spelling_fixture() {
        let f = load_fixtures();
        for (k, expected) in &f.year {
            let n: u64 = k.parse().expect("numeric key");
            let actual = expand_year_eng(SupportedYear::admit(n).expect("supported year fixture"))
                .map(|spoken| spoken.to_string());
            assert_eq!(
                actual.as_ref(),
                Some(expected),
                "year({n}), actual: {actual:?}, CHAT spelling: {expected:?}"
            );
        }
    }

    /// Decade composition: year + pluralize. Spot-check the cases
    /// users will actually see (Whisper "1950s" / "80s" output).
    /// Guards: English decades pluralize the admitted spoken year form.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. Ten authored cases from short
    ///   decades through century-aligned twenty nine nineties pin the lexical pluralization policy.
    /// State: none
    /// Concurrency: none
    #[test]
    fn decade_pluralizes_year_form() {
        for (n, expected) in [
            (1950, "nineteen fifties"),
            (1920, "nineteen twenties"),
            (1900, "nineteen hundreds"),
            (2010, "twenty tens"),
            (80, "eighties"),
            (20, "twenties"),
            (10, "tens"),
            (90, "nineties"),
            (1100, "eleven hundreds"),
            (2990, "twenty nine nineties"),
        ] {
            let admitted = SupportedDecade::admit(n).expect("supported decade control");
            let actual = expand_decade_eng(admitted).map(|spoken| spoken.to_string());
            assert_eq!(actual.as_deref(), Some(expected));
        }
    }

    /// Checked admission owns the range; unsupported values cannot reach composition.
    /// Guards: English ordinal admission bounds numeric composition at its raw edge.
    /// Kind: boundary
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. Boundary integers through unsigned
    ///   maximum and zero-padded overflowing suffix tokens must admit or preserve their exact
    ///   source appropriately.
    /// State: none
    /// Concurrency: none
    #[test]
    fn ordinal_admission_bounds_composition_and_preserves_rejected_spelling() {
        for value in [0, 19, 99, 999, 9999] {
            assert_eq!(
                SupportedOrdinal::admit(value).map(|n| u64::from(n.0)),
                Some(value)
            );
        }
        for value in [10_000, 1_000_000, u64::MAX] {
            assert!(SupportedOrdinal::admit(value).is_none());
        }
        // A leading zero in CHAT denotes omission; this is the raw string API,
        // not an invented CHAT fixture that bypasses that grammar distinction.
        for input in [
            "010001st",
            "00010002nd",
            "10003rd",
            "18446744073709551615th",
        ] {
            assert_eq!(crate::num_words::expanded(input, "eng"), input);
        }
    }
}
