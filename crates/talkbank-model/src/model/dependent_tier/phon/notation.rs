//! Lexical Phon notation admitted from the shared symbol registry.
//!
//! These types establish their stated lexical property only. In particular,
//! they do not establish the source-word phone segmentation defined by D8.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

use crate::generated::symbol_sets::{
    is_phon_alignment_mark, is_phon_bare_mark, is_phon_group_delimiter,
};
use crate::model::NonEmptyString;

use super::parse::{PhonToken, PhonTokenError};

/// One of the seven uncoded marks in the syllabification grammar.
///
/// The private scalar is admitted only through the registry-owned class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhonBareMark(char);

impl PhonBareMark {
    /// Admit a scalar from the specification's bare-mark character class.
    #[must_use]
    pub fn new(character: char) -> Option<Self> {
        is_phon_bare_mark(character).then_some(Self(character))
    }

    /// The original marker, without a syllable constituent code.
    #[must_use]
    pub const fn as_char(self) -> char {
        self.0
    }
}

/// A complete Phon inter-word pause token, borrowed from immutable source
/// text with its authored spelling.
///
/// # The one definition of a Phon pause
///
/// Every reader of a pause (a `%mod` or `%pho` word, a word inside a
/// phonetic group, a `%modsyl` or `%phosyl` word, a `%phoaln` side) asks
/// this type and nothing else. It admits exactly these spellings:
///
/// | Form | Examples |
/// | --- | --- |
/// | untimed | `(.)`, `(..)`, `(...)` |
/// | `(digit+)` | `(2)` |
/// | `(digit+ "." digit*)` | `(2.)`, `(2.5)` |
/// | `(digit+ ":" digit+ "." digit*)` | `(1:3.)`, `(1:3.5)` |
///
/// It does NOT admit minutes and seconds without a dot, `(1:3)`. The
/// upstream Phon grammar of the 1.0 draft writes
/// `digit+ ":" digit+ ("." digit*)?`, with the dot optional, while its prose
/// describes a timed pause as CHAT writes one, and the later example
/// `invalid-4-1-timed-pause-without-dot` refuses `(1:3)` under rule 4.1.
/// Both CHAT lexers read `(1:3)` on a `%mod` or `%pho` line as a word; it is
/// not a pause, so D8 refuses it (E773), as it refuses every malformed
/// `%mod` or `%pho` word.
/// [`PHON_PAUSE_PATTERN`] states the same set as a regular expression.
///
/// This type does not change the separate main-tier CHAT pause grammar or
/// require a bounded floating-point representation of the duration.
/// Recognition and source projections retain this proof without copying text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PhonPauseRef<'a>(&'a str);

/// The spellings [`PhonPauseRef::new`] admits, as an unanchored regular
/// expression fragment for JSON schemas. A test holds the two together.
pub const PHON_PAUSE_PATTERN: &str = r"\((?:\.{1,3}|[0-9]+(?:\.[0-9]*)?|[0-9]+:[0-9]+\.[0-9]*)\)";

impl<'a> PhonPauseRef<'a> {
    /// Admit `text` when it is, as a whole, one of the pause spellings in
    /// the type's table.
    pub(crate) fn new(text: &'a str) -> Option<Self> {
        let after_open = text.strip_prefix('(')?;
        let inner = after_open.strip_suffix(')')?;
        let admitted = match inner {
            "." | ".." | "..." => true,
            number => match number.split_once(':') {
                // Minutes and seconds: the seconds must carry their dot.
                Some((minutes, seconds)) => digits(minutes) && dotted_decimal(seconds),
                // Seconds alone: the dot is optional.
                None => digits(number) || dotted_decimal(number),
            },
        };
        admitted.then_some(Self(text))
    }

    pub(crate) const fn as_str(self) -> &'a str {
        self.0
    }
}

/// A nonempty alignment side with the lexical property required by rule 2.1.
///
/// One Phon token (nonempty, no U+0020, no line break), judged by the same
/// check every other Phon token passes. The whole pause token is exempt from
/// mark removal. Other sides contain no pair separator, null symbol, group
/// delimiter or D3 mark. Source-phone identity remains a separate,
/// source-bound check; this type does not certify D8.
///
/// JSON takes the same route as a CHAT line: the value is a string that
/// [`Self::new`] admits, and the schema's `pattern` states the same refusal.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, SemanticEq, SpanShift)]
#[serde(try_from = "String")]
pub struct AlignmentSegment(NonEmptyString);

/// Written as the string it holds, borrowed: serializing copies nothing.
impl Serialize for AlignmentSegment {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl AlignmentSegment {
    /// Admit a non-null side without changing its spelling.
    pub fn new(text: &str) -> Result<Self, AlignmentSegmentError> {
        // The one token check: emptiness, U+0020 and line breaks are refused
        // here for a CHAT side and a JSON side alike. The owned text is built
        // from the token's proof, with no intermediate string.
        let token = PhonToken::single(text).map_err(|error| match error {
            PhonTokenError::Empty => AlignmentSegmentError::Empty,
            PhonTokenError::Separated => AlignmentSegmentError::Separated,
        })?;
        if PhonPauseRef::new(text).is_none()
            && let Some(character) = text.chars().find(|&character| forbidden_in_side(character))
        {
            return Err(AlignmentSegmentError::ForbiddenCharacter(character));
        }
        Ok(Self(token.non_empty().into_owned()))
    }

    /// The exact admitted lexical side.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// Whether a character may not stand in a side that is not a pause: the pair
/// separator, the arrow, the null symbol, a D3 mark or a group delimiter.
/// The token separators are refused before this is asked.
const fn forbidden_in_side(character: char) -> bool {
    matches!(character, ',' | '\u{2194}' | '\u{2205}')
        || is_phon_alignment_mark(character)
        || is_phon_group_delimiter(character)
}

impl TryFrom<String> for AlignmentSegment {
    type Error = AlignmentSegmentError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl JsonSchema for AlignmentSegment {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "AlignmentSegment".into()
    }

    /// The pattern is derived from the predicates [`AlignmentSegment::new`]
    /// uses, so it cannot name a different set of characters: a pause, or a
    /// run of characters none of which is a token separator or forbidden in
    /// a side. It states everything the constructor checks.
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "One non-null side of a `%phoaln` pair, exactly as written: a Phon pause, or one nonempty token with no space (U+0020), no line break, no comma, no arrow (U+2194), no null symbol (U+2205), no group delimiter and no mark that Phon definition D3 removes. A null side is JSON `null`, never a string.",
            "type": "string",
            "minLength": 1,
            "pattern": alignment_segment_pattern()
        })
    }
}

/// The JSON-schema pattern of an [`AlignmentSegment`], built by asking the
/// constructor's own predicate about every character.
fn alignment_segment_pattern() -> &'static str {
    use std::fmt::Write;
    // The registry is immutable for this executable. Retain the completed
    // Unicode traversal so subsequent schemas borrow the same pattern.
    static PATTERN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    PATTERN.get_or_init(|| {
        let mut class = String::from(r" \r\n");
        for character in (0..=u32::from(char::MAX)).filter_map(char::from_u32) {
            if forbidden_in_side(character) {
                let mut units = [0u16; 2];
                for unit in character.encode_utf16(&mut units) {
                    // Writing to a `String` cannot fail.
                    let _ = write!(class, "\\u{unit:04x}");
                }
            }
        }
        format!("^(?:{PHON_PAUSE_PATTERN}|[^{class}]+)$")
    })
}

/// The lexical reason a non-null alignment side was refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AlignmentSegmentError {
    /// An omitted side is not an explicit `∅`.
    #[error("empty alignment side; write '∅' for a null side")]
    Empty,
    /// A side is one token: it holds no U+0020 and no line break.
    #[error("alignment side contains a space or a line break")]
    Separated,
    /// D3 marks and structural delimiters cannot be sound columns.
    #[error("alignment side contains forbidden character {0:?}")]
    ForbiddenCharacter(char),
}

fn digits(text: &str) -> bool {
    let Some((first, rest)) = text.as_bytes().split_first() else {
        return false;
    };
    first.is_ascii_digit() && rest.iter().all(u8::is_ascii_digit)
}

/// `digit+ "." digit*`: a number that carries its dot.
fn dotted_decimal(text: &str) -> bool {
    text.split_once('.').is_some_and(|(integer, fraction)| {
        digits(integer) && fraction.as_bytes().iter().all(u8::is_ascii_digit)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test concurrency phon-notation-isolation: onceLock publishes one immutable pattern safely.
    // No test resets the cache or asserts which test initializes it.

    // Test state phon-notation-state: the deterministic schema pattern is initialized once per
    // process by OnceLock. Regexes, raw texts and schema values are local.

    /// Guards: An unbounded 400-digit pause borrows its exact original spelling.
    /// Kind: measurement
    /// Not a type: `PhonPauseRef` and `AlignmentSegment` have private lexical admission, and `OnceLock`
    ///   retains the completed immutable schema pattern. The borrowed type prevents dangling
    ///   references, while actual pointer preservation and lexical acceptance still require
    ///   observation.
    /// State: [phon-notation-state]
    /// Concurrency: [phon-notation-isolation]
    #[test]
    fn a_pause_borrows_its_source_spelling() -> Result<(), Box<dyn std::error::Error>> {
        let source = format!("({})", "9".repeat(400));
        let borrowed = PhonPauseRef::new(&source).ok_or("unbounded lexical duration")?;
        assert!(std::ptr::eq(borrowed.as_str(), source.as_str()));
        Ok(())
    }

    /// Spellings that are pauses, and spellings that are not. `(1:3)` is in
    /// the second list on purpose: see the type's documentation.
    const PAUSES: &[&str] = &[
        "(.)", "(..)", "(...)", "(2)", "(02)", "(2.)", "(2.5)", "(1:3.)", "(1:3.5)", "(1:02.5)",
        "(1.5)", "(02.50)",
    ];
    const NOT_PAUSES: &[&str] = &[
        "(1:3)", "(1:02)", "()", "(....)", "(-2)", "(.5)", "(1:)", "(1:.5)", "(:3.5)", "(1::2)",
        "(2:3:4)", "(2:3:4.)", "(1.2.3)", "( 2)", "(²)", "", ".", "(.", ".)", "(. )", "(a)", "(x)",
        "(+1.5)", "k:O",
    ];

    /// Guards: Pause admission follows the listed decimal, dotted-colon and punctuation forms.
    /// Kind: boundary
    /// Not a type: `PhonPauseRef` and `AlignmentSegment` have private lexical admission, and `OnceLock`
    ///   retains the completed immutable schema pattern. Incoming parentheses and digits must be
    ///   classified before any pause proof exists.
    /// State: [phon-notation-state]
    /// Concurrency: [phon-notation-isolation]
    #[test]
    fn pause_admission_is_exactly_the_documented_table() -> Result<(), Box<dyn std::error::Error>> {
        for source in PAUSES {
            let pause = PhonPauseRef::new(source).ok_or("specified pause")?;
            assert_eq!(pause.as_str(), *source);
        }
        for source in NOT_PAUSES {
            assert!(PhonPauseRef::new(source).is_none(), "{source:?}");
        }
        Ok(())
    }

    /// The schema patterns say what the constructors do.
    /// Guards: Pause and segment regexes agree with constructor admission on legal and forbidden
    ///   spellings.
    /// Kind: wire
    /// Not a type: `PhonPauseRef` and `AlignmentSegment` have private lexical admission, and `OnceLock`
    ///   retains the completed immutable schema pattern. The cached result prevents recomputation,
    ///   while equivalence of emitted regex behavior and lexical predicates remains dynamic.
    /// State: [phon-notation-state]
    /// Concurrency: [phon-notation-isolation]
    #[test]
    fn the_schema_patterns_agree_with_the_constructors() -> Result<(), Box<dyn std::error::Error>> {
        let pause = regex::Regex::new(&format!("^(?:{PHON_PAUSE_PATTERN})$"))
            .map_err(|error| format!("pattern: {error:?}"))?;
        for source in PAUSES.iter().chain(NOT_PAUSES) {
            assert_eq!(
                pause.is_match(source),
                PhonPauseRef::new(source).is_some(),
                "{source:?}"
            );
        }
        let side = regex::Regex::new(alignment_segment_pattern())
            .map_err(|error| format!("pattern: {error:?}"))?;
        for source in PAUSES.iter().chain(NOT_PAUSES).chain(&[
            "k",
            "ãː",
            "t͡sʰ",
            "*",
            "a\u{00a0}",
            "a\tb",
            "a b",
            "a\nb",
            "a\rb",
            "a,b",
            "a↔b",
            "∅",
            "‹a",
            "a›",
            "ˈa",
            "a.b",
            "a+b",
            "a⁵",
        ]) {
            assert_eq!(
                side.is_match(source),
                AlignmentSegment::new(source).is_ok(),
                "{source:?}"
            );
        }
        let schema = schemars::schema_for!(AlignmentSegment);
        assert_eq!(
            schema.get("pattern"),
            Some(&serde_json::json!(alignment_segment_pattern()))
        );
        Ok(())
    }

    /// JSON admits a side by the constructor and by nothing else.
    /// Guards: Alignment-side JSON preserves a pause and refuses empty, separated or comma-bearing
    ///   sides.
    /// Kind: wire
    /// Not a type: `PhonPauseRef` and `AlignmentSegment` have private lexical admission, and `OnceLock`
    ///   retains the completed immutable schema pattern. External JSON must pass the same lexical
    ///   admission instead of forging a private segment.
    /// State: [phon-notation-state]
    /// Concurrency: [phon-notation-isolation]
    #[test]
    fn a_side_from_json_passes_the_one_token_check() -> Result<(), Box<dyn std::error::Error>> {
        let side: AlignmentSegment = serde_json::from_str("\"(2.5)\"")?;
        assert_eq!(serde_json::to_string(&side)?, "\"(2.5)\"");
        for refused in ["\"\"", "\"a b\"", "\"a\\nb\"", "\"a\\rb\"", "\"a,b\""] {
            assert!(
                serde_json::from_str::<AlignmentSegment>(refused).is_err(),
                "{refused}"
            );
        }
        assert_eq!(
            AlignmentSegment::new("a\nb"),
            Err(AlignmentSegmentError::Separated)
        );
        assert_eq!(AlignmentSegment::new(""), Err(AlignmentSegmentError::Empty));
        Ok(())
    }
}
