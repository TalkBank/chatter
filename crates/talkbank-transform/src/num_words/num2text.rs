//! Number-to-text expansion for CHAT content.
//!
//! Converts digit strings to their word-form equivalents so generated CHAT
//! satisfies E220 (digits are not allowed in words for languages that do not
//! permit them). Uses language-specific lexical tables (NUM2LANG) plus
//! Chinese/Japanese/Cantonese via `num2chinese`.
//!
//! Also handles currency-prefixed numbers (e.g. "$12" → "twelve dollars").
//!
//! The expansion chain:
//! 1. Strip recognized currency prefix/suffix → expand digits → append currency word
//! 2. If not all digits → no reading
//! 3. If Chinese/Japanese/Cantonese → `num2chinese`
//! 4. English/Spanish → language-specific cardinal composition
//! 5. Otherwise → exact NUM2LANG table lookup only
//! 6. If unsupported → no reading ([`NoSpokenReading`]); the caller keeps its token
//!
//! Every step builds a [`SpokenNumber`], words admitted as they are made.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use talkbank_model::model::LanguageCode;
use talkbank_model::{WordTextLiteral, word_text};

use super::num2chinese::{ChineseScript, num2chinese};
use super::spoken::{NoSpokenReading, SpokenNumber};

/// Language-specific number-to-word tables loaded from JSON at compile time.
///
/// Keys are ISO 639-3 language codes. Values are BTreeMaps where keys are
/// number strings (e.g. "1", "21", "100") and values are word forms.
// Data is compile-time-constant: `include_str!` embeds the JSON at build time.
#[allow(clippy::unwrap_used)]
pub(super) static NUM2LANG: LazyLock<BTreeMap<String, BTreeMap<String, String>>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../data/num2lang.json")).unwrap());

/// Currency symbols we recognize, mapped to their English word forms.
///
/// For non-English languages, ASR models overwhelmingly produce these same
/// ASCII/Unicode symbols. We expand to the English currency word since CHAT
/// format just needs *some* non-digit word; the morphosyntax pass will tag
/// it properly later.
const CURRENCY_PREFIXES: &[(&str, WordTextLiteral)] = &[
    ("$", word_text!("dollars")),
    ("€", word_text!("euros")),
    ("£", word_text!("pounds")),
    ("¥", word_text!("yen")),
    ("₹", word_text!("rupees")),
    ("₩", word_text!("won")),
    ("₽", word_text!("rubles")),
];

const CURRENCY_SUFFIXES: &[(&str, WordTextLiteral)] =
    &[("€", word_text!("euros")), ("₹", word_text!("rupees"))];

/// Em-dash / en-dash characters that typography (or an ASR provider) may
/// substitute for a plain hyphen inside a number token; both are normalized to
/// ASCII `-` before the dash-split. Named `\u{...}` constants per the house
/// rule that raw dash characters never appear in source.
const EM_DASH: char = '\u{2014}';
const EN_DASH: char = '\u{2013}';

/// Try to expand a digit-leading hyphenated compound in place.
///
/// ASR providers sometimes emit compounds like `"17-year-old"` or
/// `"3-star"` where the leading component is a pure digit string. Such
/// words are structurally valid CHAT (tree-sitter accepts hyphen
/// compounds) but fail E220 ("numeric digits not allowed") in languages
/// outside the digit-permitting set. Rewriting the leading digit group
/// to its spelled-out form (`"seventeen-year-old"`) preserves the
/// compound shape while satisfying E220.
///
/// Returns `Some(rewritten)` when the pattern matches and expansion
/// produced a different string. Returns `None` otherwise (caller keeps
/// the original token). Digit-permitting languages skip this; their
/// digits are already legal on the main tier, so there's no need to
/// reshape the token.
fn try_expand_digit_leading_hyphen(word: &str, lang: &str) -> Option<SpokenNumber> {
    if talkbank_model::validation::language_allows_numbers(lang) {
        return None;
    }
    let (prefix, rest) = word.split_once('-')?;
    if prefix.is_empty() || !prefix.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if rest.is_empty() || !rest.chars().next()?.is_alphabetic() {
        return None;
    }
    // The hyphen joins the rest to the last spoken word (`twenty one-year-old`
    // keeps `twenty` a word of its own), so only that word is respelled.
    expand_single_number(prefix, lang)?.respell_last(|last| format!("{last}-{rest}"))
}

/// Try to strip a currency symbol and expand the remaining digits.
///
/// Returns `Some(expanded)` if a currency symbol was found and the remainder
/// is a valid digit string. Returns `None` otherwise.
fn try_expand_currency(word: &str, lang: &str) -> Option<SpokenNumber> {
    // Check prefixes: "$12" → "twelve dollars"
    for &(symbol, currency_word) in CURRENCY_PREFIXES {
        if let Some(rest) = word.strip_prefix(symbol) {
            let rest = rest.trim();
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                let expanded = expand_single_number(rest, lang)?;
                return Some(expanded.then(SpokenNumber::word(currency_word)));
            }
        }
    }

    // Check suffixes: "12€" → "twelve euros"
    for &(symbol, currency_word) in CURRENCY_SUFFIXES {
        if let Some(rest) = word.strip_suffix(symbol) {
            let rest = rest.trim();
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                let expanded = expand_single_number(rest, lang)?;
                return Some(expanded.then(SpokenNumber::word(currency_word)));
            }
        }
    }

    None
}

/// Read a written token aloud in the given language, as CHAT words.
///
/// Handles:
/// - Pure digit strings ("42" → "forty two"; English compounds take a space,
///   as the CHAT manual asks, since CHAT reserves the hyphen for morphemes)
/// - Dash-separated digit groups ("21-22" → "twenty one twenty two")
/// - Currency-prefixed numbers ("$12" → "twelve dollars")
/// - Dutch whole-token suffix ordinals, ranks 1..=1000 ("29e" → "negenentwintigste")
///
/// English decades require multiples of ten in 0-90 shorthand or 1100-2990
/// full-year form.
///
/// # Arguments
/// * `word` - The written token to read.
/// * `lang` - ISO 639-3 language code.
///
/// # Errors
/// [`NoSpokenReading`] when Chatter has no decided reading of `word` in
/// `lang`: the caller keeps its token as written. Nothing is partially
/// rewritten.
pub fn expand_number(word: &str, lang: &str) -> Result<SpokenNumber, NoSpokenReading> {
    read_token(word, lang).ok_or(NoSpokenReading)
}

/// What [`expand_number`] reads, with `None` for no reading.
fn read_token(word: &str, lang: &str) -> Option<SpokenNumber> {
    // Suffix forms are language-specific. They must be recognized before
    // cardinal expansion, without rewriting another language's suffix tokens.
    if lang.eq_ignore_ascii_case("eng") {
        if let Some(expanded) = try_expand_eng_ordinal(word) {
            return Some(expanded);
        }
        if let Some(expanded) = try_expand_eng_decade(word) {
            return Some(expanded);
        }
    } else if lang.eq_ignore_ascii_case("nld")
        && let Some(expanded) = super::ordinal_nld::try_expand_ordinal(word)
    {
        return Some(expanded);
    }

    // Normalize dashes
    let normalized = word.replace([EM_DASH, EN_DASH], "-");

    // Handle dash-separated digit groups (e.g. "21-22", or em/en-dash-joined).
    // Only split if ALL parts are pure digit strings; words containing
    // dashes (like French "quatre-vingt") must not be split.
    if normalized.contains('-') {
        let parts: Vec<&str> = normalized.split('-').collect();
        let all_digit_parts = parts.len() > 1
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
        if all_digit_parts {
            // Each group is read on its own, one after the other; a group
            // with no reading leaves the whole token unread.
            let mut groups = parts.iter().map(|part| expand_single_number(part, lang));
            let first = groups.next()??;
            return groups.try_fold(first, |read, next| Some(read.then(next?)));
        }

        // Digit-leading hyphen compound ("17-year-old", "3-star"): only the
        // leading component is digits, the rest is alphabetic. Structurally
        // valid CHAT but fails E220 in digit-rejecting languages, so we
        // rewrite the leading group in place to preserve the compound.
        if let Some(rewritten) = try_expand_digit_leading_hyphen(&normalized, lang) {
            return Some(rewritten);
        }
    }

    // Try currency expansion before pure-digit check
    if let Some(expanded) = try_expand_currency(&normalized, lang) {
        return Some(expanded);
    }

    expand_single_number(&normalized, lang)
}

/// A number its caller holds, with what it is read as. A caller with the
/// value (not a written token) states it here instead of spelling `21st`
/// to have it read back.
///
/// Only readings Chatter has decided are inputs: a time, a range or an
/// amount of money has no decided CHAT spelling as a typed value, so none
/// is a variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Numeral {
    /// A cardinal, read as [`expand_number`] reads its digits (`21` is
    /// `twenty one`).
    Cardinal(u64),
    /// An ordinal: English 0 to 9999 (`21` is `twenty first`), Dutch 1 to
    /// 1000 (`29` is `negenentwintigste`); no other language reads one.
    Ordinal(u64),
}

/// Read `numeral` aloud in `language`, as CHAT words: the same composers,
/// and so the same words, as [`expand_number`] gives for the written token
/// (`21`, `21st`).
///
/// # Errors
/// [`NoSpokenReading`] when Chatter has no decided reading: the language
/// has no number table or no ordinals, or the value is outside the range a
/// composer reads.
pub fn spell_number(
    numeral: Numeral,
    language: &LanguageCode,
) -> Result<SpokenNumber, NoSpokenReading> {
    let lang = language.as_str();
    let read = match numeral {
        Numeral::Cardinal(value) => CardinalReader::of(lang).and_then(|reader| reader.read(value)),
        Numeral::Ordinal(rank) if lang.eq_ignore_ascii_case("eng") => {
            super::ordinal_year_eng::SupportedOrdinal::admit(rank)
                .and_then(super::ordinal_year_eng::expand_ordinal_eng)
        }
        Numeral::Ordinal(rank) if lang.eq_ignore_ascii_case("nld") => {
            super::ordinal_nld::ordinal(rank)
        }
        Numeral::Ordinal(_) => None,
    };
    read.ok_or(NoSpokenReading)
}

/// A number table: the exact phrases one language spells.
type NumberTable = BTreeMap<String, String>;

/// The composer that reads cardinals in a language, chosen once from its
/// code. A closed set, so a cardinal is read by exactly one of them.
#[derive(Clone, Copy)]
enum CardinalReader {
    /// Chinese characters, one word, simplified or traditional.
    Chinese(ChineseScript),
    /// Spanish composition over the `spa` table.
    Spanish(&'static NumberTable),
    /// English composition over the `eng` table.
    English(&'static NumberTable),
    /// Exact table phrases only, for every other language with a table.
    Table(&'static NumberTable),
}

impl CardinalReader {
    /// The reader for `lang` (ISO 639-3, any case), or `None` when Chatter
    /// reads no cardinals in it.
    fn of(lang: &str) -> Option<Self> {
        let lang = lang.to_lowercase();
        match lang.as_str() {
            "zho" | "cmn" => return Some(Self::Chinese(ChineseScript::Simplified)),
            "jpn" | "yue" => return Some(Self::Chinese(ChineseScript::Traditional)),
            _ => {}
        }
        let table = NUM2LANG.get(&lang)?;
        Some(match lang.as_str() {
            "spa" => Self::Spanish(table),
            "eng" => Self::English(table),
            _ => Self::Table(table),
        })
    }

    /// Read the cardinal `n`.
    fn read(self, n: u64) -> Option<SpokenNumber> {
        match self {
            // A Chinese numeral is one word, written without spaces.
            Self::Chinese(script) => SpokenNumber::one_word(&num2chinese(n, script)),
            Self::Spanish(table) => super::spanish_cardinal::expand(n, table).ok(),
            // English table phrases include their multiplier ("one
            // thousand"); they are not scale-unit names for generic
            // multiplication, so English composes its own.
            Self::English(table) => super::english_cardinal::expand(n, table),
            Self::Table(table) => SpokenNumber::from_phrase(table.get(&n.to_string())?),
        }
    }
}

/// Admit an expansion only when a reviewed composer or exact entry supplies it.
/// `None` means unsupported input, never a partially rewritten numeral.
fn expand_single_number(word: &str, lang: &str) -> Option<SpokenNumber> {
    if !word.chars().all(|c| c.is_ascii_digit()) || word.is_empty() {
        return None;
    }
    match CardinalReader::of(lang)? {
        // A table-only language reads the token exactly as its table spells
        // the key, so a leading zero (`007`) has no reading there.
        CardinalReader::Table(table) => SpokenNumber::from_phrase(table.get(word)?),
        reader @ (CardinalReader::Chinese(_)
        | CardinalReader::Spanish(_)
        | CardinalReader::English(_)) => reader.read(word.parse().ok()?),
    }
}

// ---------------------------------------------------------------------------
// English ordinal / decade helpers
// ---------------------------------------------------------------------------

/// English ordinal suffixes that follow a digit string.
const ORDINAL_SUFFIXES_EN: &[&str] = &["st", "nd", "rd", "th"];

/// If `word` is an English ordinal suffix form (`"3rd"`, `"21st"`),
/// strip the suffix, parse the digit prefix, and route to
/// `ordinal_year_eng::expand_ordinal_eng`. Returns `None` for any
/// non-matching or unsupported token so the caller falls through to its other
/// detection branches.
fn try_expand_eng_ordinal(word: &str) -> Option<SpokenNumber> {
    for suffix in ORDINAL_SUFFIXES_EN {
        if let Some(stem) = word.strip_suffix(suffix)
            && !stem.is_empty()
            && stem.chars().all(|c| c.is_ascii_digit())
            && let Ok(n) = stem.parse::<u64>()
        {
            let admitted = super::ordinal_year_eng::SupportedOrdinal::admit(n)?;
            return super::ordinal_year_eng::expand_ordinal_eng(admitted);
        }
    }
    None
}

/// If `word` is an English decade form (`"1950s"`, `"80s"`), strip
/// the trailing `s`, parse the digit stem, and route to
/// `ordinal_year_eng::expand_decade_eng`.
fn try_expand_eng_decade(word: &str) -> Option<SpokenNumber> {
    let stem = word.strip_suffix('s')?;
    if stem.is_empty() {
        return None;
    }
    if !stem.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n: u64 = stem.parse().ok()?;
    let admitted = super::ordinal_year_eng::SupportedDecade::admit(n)?;
    super::ordinal_year_eng::expand_decade_eng(admitted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::num_words::expanded;

    /// Guards: Alphabetic and mixed tokens retain their original spelling.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The concrete hello and abc123 bytes
    ///   must remain unchanged under English expansion.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_non_digit_passthrough() {
        assert_eq!(expanded("hello", "eng"), "hello");
        assert_eq!(expanded("abc123", "eng"), "abc123");
    }

    /// Guards: English cardinal anchors use authored dictionary spellings.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. One five ten and ninety nine have
    ///   specific lexical outputs independent of numeric admission, the last spaced as the CHAT
    ///   manual asks rather than hyphenated.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_english_basic() {
        assert_eq!(expanded("5", "eng"), "five");
        assert_eq!(expanded("1", "eng"), "one");
        assert_eq!(expanded("10", "eng"), "ten");
        assert_eq!(expanded("99", "eng"), "ninety nine");
    }

    /// Guards: English hundreds use the hundred composition unit.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The literal one-hundred input must
    ///   retain its expected English scale word.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_english_hundreds() {
        let result = expanded("100", "eng");
        assert!(
            result.contains("hundred") || result.contains("one hundred"),
            "got: {result}"
        );
    }

    /// Guards: Spanish single digits use the selected language table.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The one and five cardinal anchors
    ///   must render uno and cinco.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_spanish() {
        assert_eq!(expanded("1", "spa"), "uno");
        assert_eq!(expanded("5", "spa"), "cinco");
    }

    /// Guards: Chinese dispatch selects simplified cardinal glyphs.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. Five forty-two and one thousand must
    ///   reach the simplified Chinese renderer.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_chinese_simplified() {
        assert_eq!(expanded("5", "zho"), "五");
        assert_eq!(expanded("42", "zho"), "四十二");
        assert_eq!(expanded("1000", "zho"), "一千");
    }

    /// Guards: Japanese dispatch selects traditional scale glyphs.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. Five and ten thousand must use the
    ///   selected Japanese rendering policy including traditional ten-thousand glyph.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_japanese() {
        assert_eq!(expanded("5", "jpn"), "五");
        assert_eq!(expanded("10000", "jpn"), "一萬"); // traditional
    }

    /// Guards: Numeric dash groups become separated spoken values.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw twenty-one dash twenty-two
    ///   input must emit a word separator.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_dash_separated() {
        // "21-22" → expand each part
        let result = expanded("21-22", "eng");
        assert!(result.contains(' '), "expected space-separated: {result}");
    }

    /// Guards: Numeric em-dash groups normalize before expansion.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The literal five em-dash six input
    ///   must retain both expanded English numerals.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_em_dash_normalized() {
        // "5<em-dash>6"; the em-dash is functional test input, written as a
        // \u escape per the house no-raw-dash rule.
        let result = expanded("5\u{2014}6", "eng");
        assert!(result.contains("five"), "got: {result}");
        assert!(result.contains("six"), "got: {result}");
    }

    /// Guards: Unrecognized language selection preserves raw numeric source.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The external xxx language code must
    ///   leave literal forty-two unchanged.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_unknown_language_passthrough() {
        assert_eq!(expanded("42", "xxx"), "42");
    }

    /// Guards: Bundled numeral dictionaries contain every promised table.
    /// Kind: contract
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. Thirteen independent language table
    ///   names must exist in the embedded dictionary artifact.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_num2lang_tables_loaded() {
        // Verify all 13 languages are present (12 original + Malayalam
        // added 2026-04-26 to address the Whisper-Hub digit emission bug).
        let expected = [
            "deu", "ell", "eng", "eus", "fra", "hrv", "ind", "jpn", "mal", "nld", "por", "spa",
            "tha",
        ];
        for lang in &expected {
            assert!(NUM2LANG.contains_key(*lang), "missing language: {lang}");
        }
    }

    /// Regression test for the 2026-04-26 Whisper-Hub Malayalam digit
    /// bug. HuggingFace Whisper fine-tunes (e.g.,
    /// `thennal/whisper-medium-ml`) transcribe spoken numbers as Arabic
    /// digits ("3") rather than Malayalam script. CHAT validation then
    /// rejects with E220 ("numeric digits not allowed in language(s)
    /// `mal`"). The `num2words` Python library has no Malayalam
    /// backend, so the Python expansion path returned the digit
    /// unchanged. Covered here at the Rust `NUM2LANG` layer so the
    /// digit is expanded before it ever reaches the validator.
    /// Guards: Malayalam single-digit anchors retain authored script spellings.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. Zero one three and nine must render
    ///   the exact supplied Malayalam dictionary glyph sequences.
    /// State: none
    /// Concurrency: none
    #[test]
    fn malayalam_single_digits_expand_to_script() {
        assert_eq!(expanded("0", "mal"), "പൂജ്യം");
        assert_eq!(expanded("1", "mal"), "ഒന്ന്");
        assert_eq!(expanded("3", "mal"), "മൂന്ന്");
        assert_eq!(expanded("9", "mal"), "ഒമ്പത്");
    }

    /// Guards: Malayalam decade and hundred anchors retain their spellings.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. Ten twenty and one hundred must use
    ///   the corresponding Malayalam dictionary entries.
    /// State: none
    /// Concurrency: none
    #[test]
    fn malayalam_anchor_decades_and_hundreds() {
        // Anchor entries the decompose path relies on for higher numbers.
        assert_eq!(expanded("10", "mal"), "പത്ത്");
        assert_eq!(expanded("20", "mal"), "ഇരുപത്");
        assert_eq!(expanded("100", "mal"), "നൂറ്");
    }

    /// Guards: Empty numeral source passes through without invented content.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The public English entry point must
    ///   preserve a zero-length source token.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_empty_string() {
        assert_eq!(expanded("", "eng"), "");
    }

    // --- currency expansion ---

    /// Guards: Dollar prefix expansion preserves words and removes digits.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw five-dollar token must emit
    ///   both five and dollars without any ASCII numeral residue.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_dollar_prefix() {
        let result = expanded("$5", "eng");
        assert!(
            result.contains("five") && result.contains("dollars"),
            "got: {result}"
        );
        assert!(!result.chars().any(|c| c.is_ascii_digit()));
    }

    /// Guards: Dollar prefix expansion composes hundred-scale currency.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw hundred-dollar input must
    ///   retain both hundred and dollars.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_dollar_large() {
        let result = expanded("$100", "eng");
        assert!(
            result.contains("hundred") && result.contains("dollars"),
            "got: {result}"
        );
    }

    /// Guards: Euro prefix expansion preserves the selected amount and currency.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The prefix euro-fifty token must
    ///   render both fifty and euros.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_euro_prefix() {
        let result = expanded("€50", "eng");
        assert!(
            result.contains("fifty") && result.contains("euros"),
            "got: {result}"
        );
    }

    /// Guards: Euro suffix expansion preserves the selected amount and currency.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The suffix fifty-euro token must
    ///   render both fifty and euros.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_euro_suffix() {
        let result = expanded("50€", "eng");
        assert!(
            result.contains("fifty") && result.contains("euros"),
            "got: {result}"
        );
    }

    /// Guards: Pound prefix expansion retains English currency spelling.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw five-pound token must emit
    ///   five and pounds.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_pound_prefix() {
        let result = expanded("£5", "eng");
        assert!(
            result.contains("five") && result.contains("pounds"),
            "got: {result}"
        );
    }

    /// Guards: Yen prefix expansion selects Japanese amount composition.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw thousand-yen token must
    ///   combine the Japanese thousand glyph and yen label.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_yen_prefix() {
        let result = expanded("¥1000", "jpn");
        assert!(
            result.contains("千") && result.contains("yen"),
            "got: {result}"
        );
    }

    /// Guards: Spanish currency expansion retains the currency suffix policy.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw thirteen-dollar token must
    ///   remove its numeral bytes while preserving the dollars suffix.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_currency_spanish() {
        let result = expanded("$13", "spa");
        assert!(result.contains("dollars"), "got: {result}");
        assert!(
            !result.contains("13"),
            "digits should be expanded: {result}"
        );
    }

    /// Guards: A bare currency symbol remains unchanged source.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The isolated dollar byte must
    ///   survive because there is no admitted numeric amount.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_dollar_sign_alone_passthrough() {
        // "$" with no digits should pass through
        assert_eq!(expanded("$", "eng"), "$");
    }

    /// Guards: A currency prefix with alphabetic payload stays unchanged.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw dollar-abc token must
    ///   survive whole-token numeric admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_dollar_non_digit_passthrough() {
        // "$abc" should pass through
        assert_eq!(expanded("$abc", "eng"), "$abc");
    }

    /// Guards: German cardinal anchors use their language dictionary.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. One and ten must render the authored
    ///   eins and zehn spellings.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_german() {
        assert_eq!(expanded("1", "deu"), "eins");
        assert_eq!(expanded("10", "deu"), "zehn");
    }

    /// Guards: French cardinal anchors use their language dictionary.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. One and five must render the
    ///   authored un and cinq spellings.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_french() {
        assert_eq!(expanded("1", "fra"), "un");
        assert_eq!(expanded("5", "fra"), "cinq");
    }

    // --- decomposition regression tests ---

    /// Guards: English teens use whole-number lexical decomposition.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw twelve token must render
    ///   twelve through the cardinal algorithm.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_twelve_not_onetwo() {
        // Previously broken: substring replacement produced "onetwo"
        assert_eq!(expanded("12", "eng"), "twelve");
    }

    /// Guards: Spanish teens retain whole-number dictionary spelling.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw thirteen token must render
    ///   trece through Spanish cardinal selection.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_thirteen_spanish() {
        assert_eq!(expanded("13", "spa"), "trece");
    }

    /// Guards: English large cardinals use scale composition without digits.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw ten-thousand token must
    ///   include thousand and eliminate all ASCII digits.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_large_number_english() {
        let result = expanded("10000", "eng");
        // Should decompose: 10 * 1000 = "ten thousand"
        assert!(
            result.contains("thousand"),
            "10000 should contain 'thousand': {result}"
        );
        assert!(
            !result.chars().any(|c| c.is_ascii_digit()),
            "should not contain digits: {result}"
        );
    }

    /// Guards: English mixed hundreds retain lower-place composition.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw two-hundred-fifty token must
    ///   retain both its hundred and tens components.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_250_english() {
        let result = expanded("250", "eng");
        assert!(
            result.contains("two hundred") && result.contains("fifty"),
            "250 should be 'two hundred fifty': {result}"
        );
    }

    /// Guards: English multi-place composition removes every numeric source digit.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw twelve-hundred-thirty-four
    ///   token must produce a fully spoken result.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_1234_english() {
        let result = expanded("1234", "eng");
        assert!(
            !result.chars().any(|c| c.is_ascii_digit()),
            "should not contain digits: {result}"
        );
    }

    /// Guards: Spanish teen currency composes a spoken amount and currency.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw twelve-dollar token must
    ///   remove its numeral substring and retain dollars.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_dollar_12_now_works() {
        // The original production failure: "$12" in Spanish
        let result = expanded("$12", "spa");
        assert!(
            !result.contains("12"),
            "$12 in Spanish should not contain raw digits: {result}"
        );
        assert!(
            result.contains("dollars"),
            "should contain currency word: {result}"
        );
    }

    /// Guards: English large currency retains scale and currency words.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw ten-thousand-dollar token
    ///   must combine thousand and dollars.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_dollar_10000_english() {
        let result = expanded("$10000", "eng");
        assert!(
            result.contains("thousand") && result.contains("dollars"),
            "got: {result}"
        );
    }

    // --- property tests ---

    use proptest::prelude::*;

    fn known_lang() -> impl Strategy<Value = &'static str> {
        prop_oneof![
            Just("eng"),
            Just("spa"),
            Just("fra"),
            Just("deu"),
            Just("zho"),
            Just("jpn"),
        ]
    }

    proptest! {
        /// Non-digit strings always pass through unchanged.
        /// Guards: Generated alphabetic tokens remain unchanged across supported languages.
        /// Kind: policy
        /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
        ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
        ///   establish the dictionary spelling or language policy. Generated ASCII letter strings
        ///   and six selected language codes exercise whole-token nonnumeric preservation.
        /// State: [proptest-owns-generated-values-state]
        /// Concurrency: [property-invocation-owns-values-isolation]
        #[test]
        fn non_digit_passthrough(word in "[a-zA-Z]{1,8}", lang in known_lang()) {
            let result = expanded(&word, lang);
            prop_assert_eq!(result, word);
        }

        /// Idempotence: expand(expand(x)) == expand(x).
        /// Once expanded to words, re-expansion is a no-op (no digits).
        /// Guards: Expanding an already spoken cardinal remains stable.
        /// Kind: policy
        /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
        ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
        ///   establish the dictionary spelling or language policy. Generated cardinals below one
        ///   thousand across six languages must reach a fixed lexical result after one expansion.
        /// State: [proptest-owns-generated-values-state]
        /// Concurrency: [property-invocation-owns-values-isolation]
        #[test]
        fn expand_is_idempotent(n in 0..1000u32, lang in known_lang()) {
            let s = n.to_string();
            let once = expanded(&s, lang);
            let twice = expanded(&once, lang);
            prop_assert_eq!(
                &once, &twice,
                "Not idempotent: '{}' -> '{}' -> '{}'", s, once, twice
            );
        }

        /// Small numbers (1-9) in known languages produce non-digit output.
        /// Guards: Supported positive single digits reach spoken output.
        /// Kind: policy
        /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
        ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
        ///   establish the dictionary spelling or language policy. Generated digits one through
        ///   nine across six languages must yield content beyond ASCII numeric bytes.
        /// State: [proptest-owns-generated-values-state]
        /// Concurrency: [property-invocation-owns-values-isolation]
        #[test]
        fn single_digit_expanded(n in 1..10u32, lang in known_lang()) {
            let s = n.to_string();
            let result = expanded(&s, lang);
            prop_assert!(
                !result.chars().all(|c| c.is_ascii_digit()),
                "Digit {} not expanded for lang {}: '{}'", n, lang, result
            );
        }

    }

    // ── Ordinal and decade expansion (English-only) ──────────────────

    /// Guards: English ordinal dispatch preserves authored irregular forms.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. Thirteenth first twenty first and
    ///   third spellings remain externally chosen lexical policy, the compound spaced as the CHAT
    ///   manual asks rather than hyphenated.
    /// State: none
    /// Concurrency: none
    #[test]
    fn expand_number_handles_english_ordinals() {
        assert_eq!(expanded("13th", "eng"), "thirteenth");
        assert_eq!(expanded("1st", "eng"), "first");
        assert_eq!(expanded("21st", "eng"), "twenty first");
        assert_eq!(expanded("3rd", "eng"), "third");
    }

    /// Guards: English decade dispatch composes century and plural forms.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The raw nineteen-fifties and
    ///   eighties tokens must render the authored spoken decades.
    /// State: none
    /// Concurrency: none
    #[test]
    fn expand_number_handles_english_decades() {
        assert_eq!(expanded("1950s", "eng"), "nineteen fifties");
        assert_eq!(expanded("80s", "eng"), "eighties");
    }

    /// Guards: English ordinal suffixes stay literal under other languages.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The Spanish entry point must
    ///   preserve raw thirteenth and nineteen-fifties source tokens.
    /// State: none
    /// Concurrency: none
    #[test]
    fn expand_number_leaves_non_english_ordinals_unchanged() {
        // Spanish ASR rarely emits suffix-form ordinals, but if one
        // arrives we don't have a Rust expander; passthrough is the
        // honest behaviour. Validator E220 catches it if the lang
        // doesn't permit digits.
        assert_eq!(expanded("13th", "spa"), "13th");
        assert_eq!(expanded("1950s", "spa"), "1950s");
    }
}
